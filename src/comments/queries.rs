use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::{error::ApiResult, models::AuthorDto, pagination::Pagination};

use super::dto::CommentDto;

const SELECT_COMMENT: &str = "SELECT c.id, c.post_id, p.slug AS post_slug, c.body,
       c.author_id, u.username AS author_username, p.author_id AS post_author_id,
       c.created_at, c.updated_at
FROM comments c
JOIN posts p ON p.id = c.post_id
JOIN users u ON u.id = c.author_id";

#[derive(Debug, sqlx::FromRow)]
pub struct CommentRow {
    pub id: i64,
    pub post_id: i64,
    pub post_slug: String,
    pub body: String,
    pub author_id: i64,
    pub author_username: String,
    pub post_author_id: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl CommentRow {
    pub fn into_dto(self) -> CommentDto {
        CommentDto {
            id: self.id,
            post_slug: self.post_slug,
            body: self.body,
            author: AuthorDto {
                id: self.author_id,
                username: self.author_username,
            },
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

pub async fn find_by_id(pool: &PgPool, id: i64) -> ApiResult<Option<CommentRow>> {
    let query = format!("{SELECT_COMMENT} WHERE c.id = $1");
    Ok(sqlx::query_as::<_, CommentRow>(&query)
        .bind(id)
        .fetch_optional(pool)
        .await?)
}

pub async fn list_for_post(
    pool: &PgPool,
    post_id: i64,
    pagination: Pagination,
) -> ApiResult<(Vec<CommentRow>, i64)> {
    let query = format!(
        "{SELECT_COMMENT}
         WHERE c.post_id = $1
         ORDER BY c.created_at ASC, c.id ASC
         LIMIT $2 OFFSET $3"
    );
    let rows = sqlx::query_as::<_, CommentRow>(&query)
        .bind(post_id)
        .bind(pagination.per_page)
        .bind(pagination.offset())
        .fetch_all(pool)
        .await?;

    let total: i64 = sqlx::query_scalar("SELECT COUNT(*)::bigint FROM comments WHERE post_id = $1")
        .bind(post_id)
        .fetch_one(pool)
        .await?;

    Ok((rows, total))
}

pub async fn resolve_published_post(pool: &PgPool, slug: &str) -> ApiResult<Option<(i64, String)>> {
    Ok(sqlx::query_as::<_, (i64, String)>(
        "SELECT id, slug FROM posts WHERE slug = $1 AND status = 'published'",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?)
}
