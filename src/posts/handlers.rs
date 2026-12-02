use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header::LOCATION},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::Deserialize;

use crate::{
    auth::session::{CurrentUser, OptionalUser},
    error::{ApiError, ApiJson, ApiResult},
    pagination::{Page, Pagination, PaginationQuery},
    state::AppState,
    tags::service as tags_service,
};

use super::{
    dto::{CreatePostRequest, PostDto, PostStatus, UpdatePostRequest},
    queries,
    slug::{slug_candidate, slugify_text},
};

#[derive(Debug, Deserialize)]
pub struct ListPostsQuery {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
    pub tag: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/posts",
    params(
        ("page" = Option<i64>, Query, description = "Page number, starting at 1"),
        ("per_page" = Option<i64>, Query, description = "Items per page, 1..100"),
        ("tag" = Option<String>, Query, description = "Filter by tag slug")
    ),
    responses((status = 200, body = Page<PostDto>)),
    tag = "posts"
)]
pub async fn list_posts(
    State(state): State<AppState>,
    Query(query): Query<ListPostsQuery>,
) -> ApiResult<Json<Page<PostDto>>> {
    let pagination = Pagination::from_query(&PaginationQuery {
        page: query.page,
        per_page: query.per_page,
    })?;
    let tag = query
        .tag
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());

    let (rows, total) = queries::list_published(&state.pool, tag.as_deref(), pagination).await?;
    let post_ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let mut tags_by_post = tags_service::tags_for_posts(&state.pool, &post_ids).await?;

    let items = rows
        .into_iter()
        .map(|row| {
            let id = row.id;
            let tags = tags_by_post.remove(&id).unwrap_or_default();
            row.into_dto(tags)
        })
        .collect();

    Ok(Json(Page::new(items, total, pagination)))
}

#[utoipa::path(
    post,
    path = "/api/posts",
    request_body = CreatePostRequest,
    responses(
        (status = 201, body = PostDto),
        (status = 401, description = "authentication required"),
        (status = 409, description = "slug is already in use"),
        (status = 422, description = "validation failed")
    ),
    tag = "posts"
)]
pub async fn create_post(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    ApiJson(payload): ApiJson<CreatePostRequest>,
) -> ApiResult<Response> {
    let input = payload.validate()?;
    let explicit_slug = input.slug.clone();
    let base_slug = explicit_slug
        .clone()
        .unwrap_or_else(|| slugify_text(&input.title));
    let published_at = if input.status == PostStatus::Published {
        Some(Utc::now())
    } else {
        None
    };

    let mut transaction = state.pool.begin().await?;
    let mut post_id = None;

    for attempt in 0..12 {
        let candidate = if explicit_slug.is_some() {
            base_slug.clone()
        } else {
            slug_candidate(&base_slug, attempt)
        };

        let inserted = sqlx::query_as::<_, (i64,)>(
            "INSERT INTO posts (author_id, slug, title, body, status, published_at)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (slug) DO NOTHING
             RETURNING id",
        )
        .bind(user.id)
        .bind(&candidate)
        .bind(&input.title)
        .bind(&input.body)
        .bind(input.status.as_str())
        .bind(published_at)
        .fetch_optional(&mut *transaction)
        .await;

        match inserted {
            Ok(Some((id,))) => {
                post_id = Some(id);
                break;
            }
            Ok(None) => {
                if explicit_slug.is_some() {
                    let _ = transaction.rollback().await;
                    return Err(ApiError::conflict("slug is already in use"));
                }
            }
            Err(error) => {
                let _ = transaction.rollback().await;
                return Err(ApiError::internal(error));
            }
        }
    }

    let Some(post_id) = post_id else {
        let _ = transaction.rollback().await;
        return Err(ApiError::conflict("could not allocate a unique slug"));
    };

    if !input.tags.is_empty() {
        tags_service::attach_tags(&mut transaction, post_id, &input.tags).await?;
    }
    transaction.commit().await?;

    let row = queries::find_by_id(&state.pool, post_id)
        .await?
        .ok_or_else(|| ApiError::internal("post missing after insert"))?;
    let cache_slug = row.slug.clone();
    let mut tags_by_post = tags_service::tags_for_posts(&state.pool, &[post_id]).await?;
    let dto = row.into_dto(tags_by_post.remove(&post_id).unwrap_or_default());

    if let Some(cache) = &state.cache {
        cache.bump_version(&cache_slug).await;
    }

    let location = format!("/api/posts/{}", dto.slug);
    let mut response = (StatusCode::CREATED, Json(dto)).into_response();
    if let Ok(value) = HeaderValue::from_str(&location) {
        response.headers_mut().insert(LOCATION, value);
    }
    Ok(response)
}

#[utoipa::path(
    get,
    path = "/api/posts/{slug}",
    params(("slug" = String, Path, description = "Post slug")),
    responses(
        (status = 200, body = PostDto),
        (status = 404, description = "post not found")
    ),
    tag = "posts"
)]
pub async fn get_post(
    State(state): State<AppState>,
    OptionalUser(user): OptionalUser,
    Path(slug): Path<String>,
) -> ApiResult<Json<PostDto>> {
    let version = if let Some(cache) = &state.cache {
        cache.version(&slug).await
    } else {
        0
    };

    if let Some(cache) = &state.cache
        && let Some(dto) = cache
            .get_json::<PostDto>(&cache.post_key(&slug, version))
            .await
    {
        return Ok(Json(dto));
    }

    let row = queries::find_by_slug(&state.pool, &slug)
        .await?
        .ok_or_else(|| ApiError::not_found("post not found"))?;

    let is_owner = user.as_ref().map(|current| current.id) == Some(row.author_id);
    if !row.is_published() && !is_owner {
        return Err(ApiError::not_found("post not found"));
    }

    let published = row.is_published();
    let post_id = row.id;
    let mut tags_by_post = tags_service::tags_for_posts(&state.pool, &[post_id]).await?;
    let dto = row.into_dto(tags_by_post.remove(&post_id).unwrap_or_default());

    if published && let Some(cache) = &state.cache {
        cache.set_json(&cache.post_key(&slug, version), &dto).await;
    }

    Ok(Json(dto))
}

#[utoipa::path(
    patch,
    path = "/api/posts/{slug}",
    params(("slug" = String, Path, description = "Post slug")),
    request_body = UpdatePostRequest,
    responses(
        (status = 200, body = PostDto),
        (status = 401, description = "authentication required"),
        (status = 403, description = "not the post author"),
        (status = 404, description = "post not found"),
        (status = 422, description = "validation failed")
    ),
    tag = "posts"
)]
pub async fn update_post(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(slug): Path<String>,
    ApiJson(payload): ApiJson<UpdatePostRequest>,
) -> ApiResult<Json<PostDto>> {
    let input = payload.validate()?;

    let row = queries::find_by_slug(&state.pool, &slug)
        .await?
        .ok_or_else(|| ApiError::not_found("post not found"))?;

    if row.author_id != user.id {
        return Err(ApiError::forbidden("only the author can update this post"));
    }

    let new_status = input
        .status
        .unwrap_or_else(|| PostStatus::from_db(&row.status));
    let published_at = match new_status {
        PostStatus::Published => row.published_at.or_else(|| Some(Utc::now())),
        PostStatus::Draft => None,
    };
    let title = input.title.unwrap_or_else(|| row.title.clone());
    let body = input.body.unwrap_or_else(|| row.body.clone());

    let mut transaction = state.pool.begin().await?;
    sqlx::query(
        "UPDATE posts
         SET title = $2, body = $3, status = $4, published_at = $5, updated_at = now()
         WHERE id = $1",
    )
    .bind(row.id)
    .bind(&title)
    .bind(&body)
    .bind(new_status.as_str())
    .bind(published_at)
    .execute(&mut *transaction)
    .await?;

    if let Some(tags) = input.tags.as_deref() {
        tags_service::replace_tags(&mut transaction, row.id, tags).await?;
    }
    transaction.commit().await?;

    let updated = queries::find_by_id(&state.pool, row.id)
        .await?
        .ok_or_else(|| ApiError::not_found("post not found"))?;
    let cache_slug = updated.slug.clone();
    let mut tags_by_post = tags_service::tags_for_posts(&state.pool, &[row.id]).await?;
    let dto = updated.into_dto(tags_by_post.remove(&row.id).unwrap_or_default());

    if let Some(cache) = &state.cache {
        cache.bump_version(&cache_slug).await;
    }

    Ok(Json(dto))
}

#[utoipa::path(
    delete,
    path = "/api/posts/{slug}",
    params(("slug" = String, Path, description = "Post slug")),
    responses(
        (status = 204, description = "post deleted"),
        (status = 401, description = "authentication required"),
        (status = 403, description = "not the post author"),
        (status = 404, description = "post not found")
    ),
    tag = "posts"
)]
pub async fn delete_post(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(slug): Path<String>,
) -> ApiResult<Response> {
    let row = queries::find_by_slug(&state.pool, &slug)
        .await?
        .ok_or_else(|| ApiError::not_found("post not found"))?;

    if row.author_id != user.id {
        return Err(ApiError::forbidden("only the author can delete this post"));
    }

    let mut transaction = state.pool.begin().await?;
    sqlx::query("DELETE FROM posts WHERE id = $1")
        .bind(row.id)
        .execute(&mut *transaction)
        .await?;
    tags_service::cleanup_orphan_tags(&mut transaction).await?;
    transaction.commit().await?;

    if let Some(cache) = &state.cache {
        cache.bump_version(&row.slug).await;
    }

    Ok(StatusCode::NO_CONTENT.into_response())
}
