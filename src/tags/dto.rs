use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, sqlx::FromRow)]
pub struct TagCountDto {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub post_count: i64,
}
