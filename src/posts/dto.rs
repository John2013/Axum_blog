use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    error::{ApiError, FieldError},
    models::{AuthorDto, TagDto},
    tags::service::normalize_tags,
    validation::{validate_body, validate_title},
};

use super::slug::is_valid_slug;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PostStatus {
    Draft,
    Published,
}

impl PostStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
        }
    }

    pub fn from_db(value: &str) -> Self {
        if value == "published" {
            Self::Published
        } else {
            Self::Draft
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreatePostRequest {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub status: Option<PostStatus>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdatePostRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub status: Option<PostStatus>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub slug: Option<serde_json::Value>,
}

#[derive(Debug)]
pub struct ValidatedCreatePost {
    pub title: String,
    pub body: String,
    pub status: PostStatus,
    pub slug: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Debug)]
pub struct ValidatedUpdatePost {
    pub title: Option<String>,
    pub body: Option<String>,
    pub status: Option<PostStatus>,
    pub tags: Option<Vec<String>>,
}

impl CreatePostRequest {
    pub fn validate(self) -> Result<ValidatedCreatePost, ApiError> {
        let title = validate_title(&self.title).map_err(single_error)?;
        let body = validate_body(&self.body, 100_000).map_err(single_error)?;
        let slug = self
            .slug
            .map(|value| validate_slug(value.trim()))
            .transpose()?;
        let tags = self
            .tags
            .map(normalize_tags)
            .transpose()?
            .unwrap_or_default();

        Ok(ValidatedCreatePost {
            title,
            body,
            status: self.status.unwrap_or(PostStatus::Draft),
            slug,
            tags,
        })
    }
}

impl UpdatePostRequest {
    pub fn validate(self) -> Result<ValidatedUpdatePost, ApiError> {
        if self.slug.is_some() {
            return Err(ApiError::validation(vec![FieldError::new(
                "slug",
                "slug cannot be changed after creation",
            )]));
        }

        if self.title.is_none()
            && self.body.is_none()
            && self.status.is_none()
            && self.tags.is_none()
        {
            return Err(ApiError::validation(vec![FieldError::new(
                "request",
                "at least one field must be provided",
            )]));
        }

        let title = self
            .title
            .map(|value| validate_title(&value))
            .transpose()
            .map_err(single_error)?;
        let body = self
            .body
            .map(|value| validate_body(&value, 100_000))
            .transpose()
            .map_err(single_error)?;
        let tags = self.tags.map(normalize_tags).transpose()?;

        Ok(ValidatedUpdatePost {
            title,
            body,
            status: self.status,
            tags,
        })
    }
}

fn validate_slug(value: &str) -> Result<String, ApiError> {
    if !is_valid_slug(value) {
        return Err(ApiError::validation(vec![FieldError::new(
            "slug",
            "must contain only lowercase latin letters, digits and single hyphens",
        )]));
    }
    Ok(value.to_string())
}

fn single_error(error: FieldError) -> ApiError {
    ApiError::validation(vec![error])
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PostDto {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub body: String,
    pub status: PostStatus,
    pub author: AuthorDto,
    pub tags: Vec<TagDto>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub published_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_defaults_to_draft() {
        let input = CreatePostRequest {
            title: "Hello".to_string(),
            body: "World".to_string(),
            status: None,
            slug: None,
            tags: None,
        }
        .validate()
        .unwrap();
        assert_eq!(input.status, PostStatus::Draft);
        assert!(input.tags.is_empty());
    }

    #[test]
    fn create_validates_fields() {
        let base = || CreatePostRequest {
            title: "Hello".to_string(),
            body: "World".to_string(),
            status: None,
            slug: None,
            tags: None,
        };

        let mut request = base();
        request.title = "   ".to_string();
        assert!(request.validate().is_err());

        let mut request = base();
        request.slug = Some("Bad Slug".to_string());
        assert!(request.validate().is_err());

        let mut request = base();
        request.tags = Some(vec!["".to_string()]);
        assert!(request.validate().is_err());
    }

    #[test]
    fn update_rejects_slug_changes_and_empty_requests() {
        let request = UpdatePostRequest {
            title: None,
            body: None,
            status: None,
            tags: None,
            slug: Some(serde_json::json!("new")),
        };
        assert!(request.validate().is_err());

        let request = UpdatePostRequest {
            title: None,
            body: None,
            status: None,
            tags: None,
            slug: None,
        };
        assert!(request.validate().is_err());
    }

    #[test]
    fn update_validates_provided_fields_only() {
        let request = UpdatePostRequest {
            title: Some("New".to_string()),
            body: None,
            status: Some(PostStatus::Published),
            tags: Some(vec!["Rust".to_string()]),
            slug: None,
        };
        let input = request.validate().unwrap();
        assert_eq!(input.title.as_deref(), Some("New"));
        assert_eq!(input.status, Some(PostStatus::Published));
        assert_eq!(input.tags, Some(vec!["rust".to_string()]));
    }
}
