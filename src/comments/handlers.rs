use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};

use crate::{
    auth::session::CurrentUser,
    error::{ApiError, ApiJson, ApiResult},
    events::CommentEvent,
    pagination::{Page, Pagination, PaginationQuery},
    state::AppState,
};

use super::{
    dto::{CommentDto, CreateCommentRequest, UpdateCommentRequest},
    queries,
};

fn post_not_found() -> ApiError {
    ApiError::not_found("post not found")
}

async fn invalidate_post_cache(state: &AppState, slug: &str) {
    if let Some(cache) = &state.cache {
        cache.bump_version(slug).await;
    }
}

#[utoipa::path(
    get,
    path = "/api/posts/{slug}/comments",
    params(
        ("slug" = String, Path, description = "Post slug"),
        ("page" = Option<i64>, Query, description = "Page number, starting at 1"),
        ("per_page" = Option<i64>, Query, description = "Items per page, 1..100")
    ),
    responses(
        (status = 200, body = Page<CommentDto>),
        (status = 404, description = "post not found")
    ),
    tag = "comments"
)]
pub async fn list_comments(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(query): Query<PaginationQuery>,
) -> ApiResult<Json<Page<CommentDto>>> {
    let pagination = Pagination::from_query(&query)?;
    let (post_id, post_slug) = queries::resolve_published_post(&state.pool, &slug)
        .await?
        .ok_or_else(post_not_found)?;

    let version = if let Some(cache) = &state.cache {
        cache.version(&post_slug).await
    } else {
        0
    };
    let cache_key = state
        .cache
        .as_ref()
        .map(|cache| cache.comments_key(&post_slug, version, pagination.page, pagination.per_page));

    if let (Some(cache), Some(key)) = (&state.cache, &cache_key)
        && let Some(page) = cache.get_json::<Page<CommentDto>>(key).await
    {
        return Ok(Json(page));
    }

    let (rows, total) = queries::list_for_post(&state.pool, post_id, pagination).await?;
    let items = rows.into_iter().map(|row| row.into_dto()).collect();
    let page = Page::new(items, total, pagination);

    if let (Some(cache), Some(key)) = (&state.cache, &cache_key) {
        cache.set_json(key, &page).await;
    }

    Ok(Json(page))
}

#[utoipa::path(
    post,
    path = "/api/posts/{slug}/comments",
    params(("slug" = String, Path, description = "Post slug")),
    request_body = CreateCommentRequest,
    responses(
        (status = 201, body = CommentDto),
        (status = 401, description = "authentication required"),
        (status = 404, description = "post not found"),
        (status = 422, description = "validation failed")
    ),
    tag = "comments"
)]
pub async fn create_comment(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(slug): Path<String>,
    ApiJson(payload): ApiJson<CreateCommentRequest>,
) -> ApiResult<Response> {
    let body = payload.validate()?;
    let (post_id, _post_slug) = queries::resolve_published_post(&state.pool, &slug)
        .await?
        .ok_or_else(post_not_found)?;

    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO comments (post_id, author_id, body) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(post_id)
    .bind(user.id)
    .bind(body)
    .fetch_one(&state.pool)
    .await?;

    let comment = queries::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::internal("comment missing after insert"))?;
    let event_slug = comment.post_slug.clone();
    let dto = comment.into_dto();

    invalidate_post_cache(&state, &event_slug).await;
    let _ = state
        .events
        .send(CommentEvent::created(post_id, event_slug, dto.clone()));

    Ok((StatusCode::CREATED, Json(dto)).into_response())
}

#[utoipa::path(
    patch,
    path = "/api/comments/{id}",
    params(("id" = i64, Path, description = "Comment id")),
    request_body = UpdateCommentRequest,
    responses(
        (status = 200, body = CommentDto),
        (status = 401, description = "authentication required"),
        (status = 403, description = "not the comment author"),
        (status = 404, description = "comment not found"),
        (status = 422, description = "validation failed")
    ),
    tag = "comments"
)]
pub async fn update_comment(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    ApiJson(payload): ApiJson<UpdateCommentRequest>,
) -> ApiResult<Json<CommentDto>> {
    let body = payload.validate()?;
    let existing = queries::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::not_found("comment not found"))?;

    if existing.author_id != user.id {
        return Err(ApiError::forbidden(
            "only the comment author can edit this comment",
        ));
    }

    sqlx::query("UPDATE comments SET body = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(body)
        .execute(&state.pool)
        .await?;

    let updated = queries::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::not_found("comment not found"))?;
    let post_slug = updated.post_slug.clone();
    let post_id = updated.post_id;
    let dto = updated.into_dto();

    invalidate_post_cache(&state, &post_slug).await;
    let _ = state
        .events
        .send(CommentEvent::updated(post_id, post_slug, dto.clone()));

    Ok(Json(dto))
}

#[utoipa::path(
    delete,
    path = "/api/comments/{id}",
    params(("id" = i64, Path, description = "Comment id")),
    responses(
        (status = 204, description = "comment deleted"),
        (status = 401, description = "authentication required"),
        (status = 403, description = "not allowed to delete this comment"),
        (status = 404, description = "comment not found")
    ),
    tag = "comments"
)]
pub async fn delete_comment(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let existing = queries::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::not_found("comment not found"))?;

    let allowed = existing.author_id == user.id || existing.post_author_id == user.id;
    if !allowed {
        return Err(ApiError::forbidden(
            "only the comment author or post author can delete this comment",
        ));
    }

    sqlx::query("DELETE FROM comments WHERE id = $1")
        .bind(id)
        .execute(&state.pool)
        .await?;

    invalidate_post_cache(&state, &existing.post_slug).await;
    let _ = state.events.send(CommentEvent::deleted(
        existing.post_id,
        existing.post_slug,
        id,
    ));

    Ok(StatusCode::NO_CONTENT.into_response())
}
