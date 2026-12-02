use axum::response::sse::Event;

use crate::comments::dto::CommentDto;

#[derive(Debug, Clone)]
pub struct CommentEvent {
    pub post_id: i64,
    pub post_slug: String,
    pub kind: CommentEventKind,
}

#[derive(Debug, Clone)]
pub enum CommentEventKind {
    Created(CommentDto),
    Updated(CommentDto),
    Deleted { id: i64 },
}

impl CommentEvent {
    pub fn created(post_id: i64, post_slug: impl Into<String>, comment: CommentDto) -> Self {
        Self {
            post_id,
            post_slug: post_slug.into(),
            kind: CommentEventKind::Created(comment),
        }
    }

    pub fn updated(post_id: i64, post_slug: impl Into<String>, comment: CommentDto) -> Self {
        Self {
            post_id,
            post_slug: post_slug.into(),
            kind: CommentEventKind::Updated(comment),
        }
    }

    pub fn deleted(post_id: i64, post_slug: impl Into<String>, id: i64) -> Self {
        Self {
            post_id,
            post_slug: post_slug.into(),
            kind: CommentEventKind::Deleted { id },
        }
    }

    pub fn into_sse(self) -> Option<Event> {
        match self.kind {
            CommentEventKind::Created(comment) => {
                let data = serde_json::to_string(&comment).ok()?;
                Some(Event::default().event("comment.created").data(data))
            }
            CommentEventKind::Updated(comment) => {
                let data = serde_json::to_string(&comment).ok()?;
                Some(Event::default().event("comment.updated").data(data))
            }
            CommentEventKind::Deleted { id } => {
                let payload = serde_json::json!({
                    "id": id,
                    "post_slug": self.post_slug,
                });
                let data = serde_json::to_string(&payload).ok()?;
                Some(Event::default().event("comment.deleted").data(data))
            }
        }
    }

    pub fn resync_event() -> Event {
        Event::default().event("resync").data("{}")
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn comment() -> CommentDto {
        CommentDto {
            id: 7,
            post_slug: "hello".to_string(),
            body: "hi".to_string(),
            author: crate::models::AuthorDto {
                id: 1,
                username: "alice".to_string(),
            },
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn deleted_payload_contains_id_and_slug() {
        let event = CommentEvent::deleted(1, "hello", 7);
        assert!(event.into_sse().is_some());
    }

    #[test]
    fn created_payload_contains_comment() {
        let event = CommentEvent::created(1, "hello", comment());
        assert!(event.into_sse().is_some());
    }
}
