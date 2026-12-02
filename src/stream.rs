use std::{convert::Infallible, time::Duration};

use async_stream::stream;
use axum::{
    extract::{Path, State},
    response::sse::{Event, KeepAlive, Sse},
};
use futures::Stream;
use tokio::sync::broadcast::error::RecvError;

use crate::{
    error::{ApiError, ApiResult},
    events::CommentEvent,
    state::AppState,
};

#[utoipa::path(
    get,
    path = "/api/posts/{slug}/comments/events",
    params(("slug" = String, Path, description = "Post slug")),
    responses(
        (status = 200, description = "Server-Sent Events stream"),
        (status = 404, description = "post not found")
    ),
    tag = "comments"
)]
pub async fn stream_comments(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> ApiResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let post_id: i64 =
        sqlx::query_scalar("SELECT id FROM posts WHERE slug = $1 AND status = 'published'")
            .bind(&slug)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| ApiError::not_found("post not found"))?;

    let mut receiver = state.events.subscribe();

    let stream = stream! {
        loop {
            match receiver.recv().await {
                Ok(event) if event.post_id == post_id => {
                    if let Some(sse) = event.into_sse() {
                        yield Ok::<Event, Infallible>(sse);
                    }
                }
                Ok(_) => {}
                Err(RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, post_id, "SSE subscriber lagged behind");
                    yield Ok::<Event, Infallible>(CommentEvent::resync_event());
                }
                Err(RecvError::Closed) => break,
            }
        }
    };

    Ok(Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    ))
}
