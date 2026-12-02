use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::{
    error::ApiResult,
    models::{AuthorDto, TagDto},
    pagination::Pagination,
};

use super::dto::{PostDto, PostStatus};

const SELECT_POST: &str = "SELECT p.id, p.author_id, p.slug, p.title, p.body, p.status,
       p.created_at, p.updated_at, p.published_at, u.username AS author_username
FROM posts p
JOIN users u ON u.id = p.author_id";

#[derive(Debug, sqlx::FromRow)]
pub struct PostRow {
    pub id: i64,
    pub author_id: i64,
    pub slug: String,
    pub title: String,
    pub body: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub published_at: Option<DateTime<Utc>>,
    pub author_username: String,
}

impl PostRow {
    pub fn is_published(&self) -> bool {
        self.status == "published"
    }

    pub fn into_dto(self, tags: Vec<TagDto>) -> PostDto {
        PostDto {
            id: self.id,
            slug: self.slug,
            title: self.title,
            body: self.body,
            status: PostStatus::from_db(&self.status),
            author: AuthorDto {
                id: self.author_id,
                username: self.author_username,
            },
            tags,
            created_at: self.created_at,
            updated_at: self.updated_at,
            published_at: self.published_at,
        }
    }
}

pub async fn find_by_slug(pool: &PgPool, slug: &str) -> ApiResult<Option<PostRow>> {
    let query = format!("{SELECT_POST} WHERE p.slug = $1");
    Ok(sqlx::query_as::<_, PostRow>(&query)
        .bind(slug)
        .fetch_optional(pool)
        .await?)
}

pub async fn find_by_id(pool: &PgPool, id: i64) -> ApiResult<Option<PostRow>> {
    let query = format!("{SELECT_POST} WHERE p.id = $1");
    Ok(sqlx::query_as::<_, PostRow>(&query)
        .bind(id)
        .fetch_optional(pool)
        .await?)
}

pub async fn list_published(
    pool: &PgPool,
    tag: Option<&str>,
    pagination: Pagination,
) -> ApiResult<(Vec<PostRow>, i64)> {
    let query = format!(
        "{SELECT_POST}
         WHERE p.status = 'published'
           AND ($1::text IS NULL OR EXISTS (
               SELECT 1 FROM post_tags pt
               JOIN tags t ON t.id = pt.tag_id
               WHERE pt.post_id = p.id AND t.slug = $1
           ))
         ORDER BY p.published_at DESC, p.id DESC
         LIMIT $2 OFFSET $3"
    );

    let rows = sqlx::query_as::<_, PostRow>(&query)
        .bind(tag)
        .bind(pagination.per_page)
        .bind(pagination.offset())
        .fetch_all(pool)
        .await?;

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint
         FROM posts p
         WHERE p.status = 'published'
           AND ($1::text IS NULL OR EXISTS (
               SELECT 1 FROM post_tags pt
               JOIN tags t ON t.id = pt.tag_id
               WHERE pt.post_id = p.id AND t.slug = $1
           ))",
    )
    .bind(tag)
    .fetch_one(pool)
    .await?;

    Ok((rows, total))
}
