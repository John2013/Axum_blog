use axum::{
    Json,
    extract::{Query, State},
};
use serde::Deserialize;

use crate::{
    error::ApiResult,
    pagination::{Page, Pagination, PaginationQuery},
    state::AppState,
};

use super::{dto::TagCountDto, service};

#[derive(Debug, Deserialize)]
pub struct ListTagsQuery {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/api/tags",
    params(
        ("page" = Option<i64>, Query, description = "Page number, starting at 1"),
        ("per_page" = Option<i64>, Query, description = "Items per page, 1..100")
    ),
    responses((status = 200, body = Page<TagCountDto>)),
    tag = "tags"
)]
pub async fn list_tags(
    State(state): State<AppState>,
    Query(query): Query<ListTagsQuery>,
) -> ApiResult<Json<Page<TagCountDto>>> {
    let pagination = Pagination::from_query(&PaginationQuery {
        page: query.page,
        per_page: query.per_page,
    })?;
    let page = service::list_tags(&state.pool, pagination).await?;
    Ok(Json(page))
}
