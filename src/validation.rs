use crate::error::{ApiError, FieldError};

#[derive(Default, Debug)]
pub struct FieldErrors {
    errors: Vec<FieldError>,
}

impl FieldErrors {
    pub fn push(&mut self, field: impl Into<String>, message: impl Into<String>) {
        self.errors.push(FieldError::new(field, message));
    }

    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn finish(self) -> Result<(), ApiError> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(ApiError::validation(self.errors))
        }
    }
}

pub fn char_len(value: &str) -> usize {
    value.chars().count()
}

pub fn normalize_username(raw: &str) -> Result<String, FieldError> {
    let value = raw.trim().to_ascii_lowercase();
    let length = char_len(&value);
    if !(3..=32).contains(&length) {
        return Err(FieldError::new(
            "username",
            "must contain between 3 and 32 characters",
        ));
    }
    if !value
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
    {
        return Err(FieldError::new(
            "username",
            "may contain only letters, digits, underscore and hyphen",
        ));
    }
    Ok(value)
}

pub fn normalize_email(raw: &str) -> Result<String, FieldError> {
    let value = raw.trim().to_ascii_lowercase();
    if !is_valid_email(&value) {
        return Err(FieldError::new("email", "must be a valid email address"));
    }
    Ok(value)
}

fn is_valid_email(value: &str) -> bool {
    if value.is_empty() || value.len() > 254 || value.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = value.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }
    domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !local.starts_with('.')
        && !local.ends_with('.')
}

pub fn validate_password(raw: &str) -> Result<(), FieldError> {
    let length = char_len(raw);
    if !(8..=128).contains(&length) {
        return Err(FieldError::new(
            "password",
            "must contain between 8 and 128 characters",
        ));
    }
    Ok(())
}

pub fn validate_title(raw: &str) -> Result<String, FieldError> {
    let value = raw.trim();
    let length = char_len(value);
    if !(1..=200).contains(&length) {
        return Err(FieldError::new(
            "title",
            "must contain between 1 and 200 characters",
        ));
    }
    Ok(value.to_string())
}

pub fn validate_body(raw: &str, max: usize) -> Result<String, FieldError> {
    let length = char_len(raw);
    if raw.trim().is_empty() {
        return Err(FieldError::new("body", "must not be empty"));
    }
    if length > max {
        return Err(FieldError::new(
            "body",
            format!("must contain at most {max} characters"),
        ));
    }
    Ok(raw.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_normalized_and_validated() {
        assert_eq!(normalize_username("  Alice_1 ").unwrap(), "alice_1");
        assert!(normalize_username("ab").is_err());
        assert!(normalize_username("bad name").is_err());
        assert!(normalize_username("a".repeat(33).as_str()).is_err());
    }

    #[test]
    fn emails_are_validated() {
        assert_eq!(
            normalize_email(" User@Example.COM ").unwrap(),
            "user@example.com"
        );
        assert!(normalize_email("not-an-email").is_err());
        assert!(normalize_email("a@@b.com").is_err());
        assert!(normalize_email("a@b").is_err());
    }

    #[test]
    fn passwords_have_length_bounds() {
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("short").is_err());
        assert!(validate_password(&"x".repeat(129)).is_err());
    }

    #[test]
    fn titles_and_bodies_have_bounds() {
        assert_eq!(validate_title(" hello ").unwrap(), "hello");
        assert!(validate_title("   ").is_err());
        assert!(validate_title(&"x".repeat(201)).is_err());
        assert!(validate_body("   ", 10).is_err());
        assert!(validate_body(&"x".repeat(11), 10).is_err());
        assert!(validate_body("hello", 10).is_ok());
    }

    #[test]
    fn field_errors_are_collected() {
        let mut errors = FieldErrors::default();
        assert!(errors.is_empty());
        errors.push("title", "bad");
        assert!(!errors.is_empty());
        let error = errors.finish().expect_err("must be an error");
        assert_eq!(error.code(), "validation_failed");
        assert_eq!(
            error.status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
    }
}
