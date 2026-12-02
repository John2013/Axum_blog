use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    error::{ApiError, FieldError},
    models::AuthorDto,
    validation::validate_body,
};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CommentDto {
    pub id: i64,
    pub post_slug: String,
    pub body: String,
    pub author: AuthorDto,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateCommentRequest {
    pub body: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateCommentRequest {
    pub body: String,
}

impl CreateCommentRequest {
    pub fn validate(self) -> Result<String, ApiError> {
        validate_body(&self.body, 5_000)
            .map_err(|error: FieldError| ApiError::validation(vec![error]))
    }
}

impl UpdateCommentRequest {
    pub fn validate(self) -> Result<String, ApiError> {
        validate_body(&self.body, 5_000)
            .map_err(|error: FieldError| ApiError::validation(vec![error]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_body_is_validated() {
        assert!(
            CreateCommentRequest {
                body: "hello".to_string()
            }
            .validate()
            .is_ok()
        );
        assert!(
            CreateCommentRequest {
                body: "   ".to_string()
            }
            .validate()
            .is_err()
        );
        assert!(
            UpdateCommentRequest {
                body: "x".repeat(5_001)
            }
            .validate()
            .is_err()
        );
    }
}
