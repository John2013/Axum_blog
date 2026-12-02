use std::collections::HashMap;

use sqlx::{PgPool, Postgres, Transaction};

use crate::{
    error::{ApiError, ApiResult},
    models::TagDto,
    pagination::{Page, Pagination},
    posts::slug::slugify_text,
    validation::{FieldErrors, char_len},
};

use super::dto::TagCountDto;

pub const MAX_TAGS_PER_POST: usize = 10;
pub const MAX_TAG_NAME_LENGTH: usize = 50;

pub fn normalize_tags(raw: Vec<String>) -> ApiResult<Vec<String>> {
    let mut errors = FieldErrors::default();
    let mut names: Vec<String> = Vec::new();

    for item in raw {
        let name = item.trim().to_lowercase();
        if name.is_empty() {
            errors.push("tags", "tag names must not be empty");
            continue;
        }
        if char_len(&name) > MAX_TAG_NAME_LENGTH {
            errors.push(
                "tags",
                format!("tag names must contain at most {MAX_TAG_NAME_LENGTH} characters"),
            );
            continue;
        }
        if !names.contains(&name) {
            names.push(name);
        }
    }

    if names.len() > MAX_TAGS_PER_POST {
        errors.push(
            "tags",
            format!("a post may contain at most {MAX_TAGS_PER_POST} tags"),
        );
    }

    errors.finish()?;
    Ok(names)
}

pub async fn get_or_create_tag(tx: &mut Transaction<'_, Postgres>, name: &str) -> ApiResult<i64> {
    if let Some((id,)) = sqlx::query_as::<_, (i64,)>("SELECT id FROM tags WHERE name = $1")
        .bind(name)
        .fetch_optional(&mut **tx)
        .await?
    {
        return Ok(id);
    }

    let base = slugify_text(name);
    for attempt in 0..12 {
        let slug = if attempt == 0 {
            base.clone()
        } else {
            format!("{base}-{}", attempt + 1)
        };

        let inserted = sqlx::query_as::<_, (i64,)>(
            "INSERT INTO tags (name, slug) VALUES ($1, $2)
             ON CONFLICT (name) DO NOTHING
             RETURNING id",
        )
        .bind(name)
        .bind(&slug)
        .fetch_optional(&mut **tx)
        .await;

        match inserted {
            Ok(Some((id,))) => return Ok(id),
            Ok(None) => {
                if let Some((id,)) =
                    sqlx::query_as::<_, (i64,)>("SELECT id FROM tags WHERE name = $1")
                        .bind(name)
                        .fetch_optional(&mut **tx)
                        .await?
                {
                    return Ok(id);
                }
            }
            Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("23505") => {
                continue;
            }
            Err(error) => return Err(ApiError::internal(error)),
        }
    }

    Err(ApiError::conflict("could not allocate a unique tag slug"))
}

pub async fn attach_tags(
    tx: &mut Transaction<'_, Postgres>,
    post_id: i64,
    names: &[String],
) -> ApiResult<()> {
    for name in names {
        let tag_id = get_or_create_tag(tx, name).await?;
        sqlx::query(
            "INSERT INTO post_tags (post_id, tag_id) VALUES ($1, $2)
             ON CONFLICT DO NOTHING",
        )
        .bind(post_id)
        .bind(tag_id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

pub async fn replace_tags(
    tx: &mut Transaction<'_, Postgres>,
    post_id: i64,
    names: &[String],
) -> ApiResult<()> {
    sqlx::query("DELETE FROM post_tags WHERE post_id = $1")
        .bind(post_id)
        .execute(&mut **tx)
        .await?;
    attach_tags(tx, post_id, names).await?;
    cleanup_orphan_tags(tx).await
}

pub async fn cleanup_orphan_tags(tx: &mut Transaction<'_, Postgres>) -> ApiResult<()> {
    sqlx::query(
        "DELETE FROM tags t
         WHERE NOT EXISTS (SELECT 1 FROM post_tags pt WHERE pt.tag_id = t.id)",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn tags_for_posts(
    pool: &PgPool,
    post_ids: &[i64],
) -> ApiResult<HashMap<i64, Vec<TagDto>>> {
    let mut result: HashMap<i64, Vec<TagDto>> = HashMap::new();
    if post_ids.is_empty() {
        return Ok(result);
    }

    let rows = sqlx::query_as::<_, (i64, i64, String, String)>(
        "SELECT pt.post_id, t.id, t.name, t.slug
         FROM post_tags pt
         JOIN tags t ON t.id = pt.tag_id
         WHERE pt.post_id = ANY($1)
         ORDER BY t.name",
    )
    .bind(post_ids)
    .fetch_all(pool)
    .await?;

    for (post_id, id, name, slug) in rows {
        result
            .entry(post_id)
            .or_default()
            .push(TagDto { id, name, slug });
    }
    Ok(result)
}

pub async fn list_tags(pool: &PgPool, pagination: Pagination) -> ApiResult<Page<TagCountDto>> {
    let items = sqlx::query_as::<_, TagCountDto>(
        "SELECT t.id, t.name, t.slug,
                COUNT(p.id) FILTER (WHERE p.status = 'published')::bigint AS post_count
         FROM tags t
         JOIN post_tags pt ON pt.tag_id = t.id
         JOIN posts p ON p.id = pt.post_id
         GROUP BY t.id
         HAVING COUNT(p.id) FILTER (WHERE p.status = 'published') > 0
         ORDER BY t.name ASC
         LIMIT $1 OFFSET $2",
    )
    .bind(pagination.per_page)
    .bind(pagination.offset())
    .fetch_all(pool)
    .await?;

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM (
            SELECT t.id
            FROM tags t
            JOIN post_tags pt ON pt.tag_id = t.id
            JOIN posts p ON p.id = pt.post_id
            WHERE p.status = 'published'
            GROUP BY t.id
         ) AS published_tags",
    )
    .fetch_one(pool)
    .await?;

    Ok(Page::new(items, total, pagination))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_normalized_and_deduplicated() {
        let tags = normalize_tags(vec![
            " Rust ".to_string(),
            "rust".to_string(),
            "PostgreSQL".to_string(),
        ])
        .unwrap();
        assert_eq!(tags, vec!["rust".to_string(), "postgresql".to_string()]);
    }

    #[test]
    fn tag_limits_are_enforced() {
        assert!(normalize_tags(vec!["".to_string()]).is_err());
        assert!(normalize_tags(vec!["x".repeat(51)]).is_err());
        let too_many: Vec<String> = (0..11).map(|index| format!("tag{index}")).collect();
        assert!(normalize_tags(too_many).is_err());
    }
}
