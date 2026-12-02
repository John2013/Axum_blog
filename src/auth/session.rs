use std::time::Duration;

use axum::{
    extract::{FromRequestParts, Request, State},
    http::{
        HeaderMap, HeaderValue,
        header::{COOKIE, SET_COOKIE},
        request::Parts,
    },
    middleware::Next,
    response::Response,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use rand::{RngCore, rngs::OsRng};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::{
    config::Config,
    error::{ApiError, ApiResult},
    models::UserDto,
    state::AppState,
};

pub const SESSION_COOKIE: &str = "session";

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub created_at: DateTime<Utc>,
}

impl From<AuthUser> for UserDto {
    fn from(user: AuthUser) -> Self {
        Self {
            id: user.id,
            username: user.username,
            email: user.email,
            created_at: user.created_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct SessionUserRow {
    expires_at: DateTime<Utc>,
    id: i64,
    username: String,
    email: String,
    created_at: DateTime<Utc>,
}

fn generate_token() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub async fn create_session(
    pool: &PgPool,
    user_id: i64,
    user_agent: Option<String>,
    ttl_seconds: i64,
) -> ApiResult<String> {
    let token = generate_token();
    let token_hash = hash_token(&token);
    let now = Utc::now();
    let expires_at = now + chrono::Duration::seconds(ttl_seconds);

    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, created_at, last_seen_at, expires_at, user_agent)
         VALUES ($1, $2, $3, $3, $4, $5)",
    )
    .bind(token_hash)
    .bind(user_id)
    .bind(now)
    .bind(expires_at)
    .bind(user_agent)
    .execute(pool)
    .await?;

    Ok(token)
}

pub async fn load_user(
    pool: &PgPool,
    token: &str,
    ttl_seconds: i64,
) -> ApiResult<Option<(AuthUser, bool)>> {
    let token_hash = hash_token(token);
    let row: Option<SessionUserRow> = sqlx::query_as(
        "SELECT s.expires_at, u.id, u.username, u.email, u.created_at
         FROM sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = $1",
    )
    .bind(&token_hash)
    .fetch_optional(pool)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    let now = Utc::now();
    if row.expires_at <= now {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(&token_hash)
            .execute(pool)
            .await?;
        return Ok(None);
    }

    let renewal_threshold = chrono::Duration::seconds(ttl_seconds / 2);
    let renewed = row.expires_at - now < renewal_threshold;
    if renewed {
        let new_expiry = now + chrono::Duration::seconds(ttl_seconds);
        sqlx::query("UPDATE sessions SET expires_at = $2, last_seen_at = $3 WHERE token_hash = $1")
            .bind(&token_hash)
            .bind(new_expiry)
            .bind(now)
            .execute(pool)
            .await?;
    }

    Ok(Some((
        AuthUser {
            id: row.id,
            username: row.username,
            email: row.email,
            created_at: row.created_at,
        },
        renewed,
    )))
}

pub async fn delete_session(pool: &PgPool, token: &str) -> ApiResult<()> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(hash_token(token))
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn cleanup_expired_sessions(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM sessions WHERE expires_at < now()")
        .execute(pool)
        .await?;
    Ok(result.rows_affected())
}

pub fn session_cookie_header(token: &str, ttl_seconds: i64, secure: bool) -> HeaderValue {
    let mut value =
        format!("{SESSION_COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={ttl_seconds}");
    if secure {
        value.push_str("; Secure");
    }
    HeaderValue::from_str(&value).expect("session cookie header is valid")
}

pub fn clear_session_cookie_header(secure: bool) -> HeaderValue {
    let mut value = format!(
        "{SESSION_COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT"
    );
    if secure {
        value.push_str("; Secure");
    }
    HeaderValue::from_str(&value).expect("cleared session cookie header is valid")
}

pub fn token_from_headers(headers: &HeaderMap) -> Option<String> {
    for header in headers.get_all(COOKIE) {
        let Ok(raw) = header.to_str() else {
            continue;
        };
        for part in raw.split(';') {
            if let Some(value) = part.trim().strip_prefix("session=")
                && !value.is_empty()
            {
                return Some(value.to_string());
            }
        }
    }
    None
}

#[derive(Clone)]
pub struct MaybeUser(pub Option<AuthUser>);

pub async fn session_middleware(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let token = token_from_headers(request.headers());
    let mut renewed_token = None;
    let mut user = None;

    if let Some(token) = token {
        match load_user(&state.pool, &token, state.config.session_ttl_seconds).await {
            Ok(Some((found, renewed))) => {
                user = Some(found);
                if renewed {
                    renewed_token = Some(token);
                }
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(error = ?error, "failed to load session");
            }
        }
    }

    request.extensions_mut().insert(MaybeUser(user));
    let mut response = next.run(request).await;

    if let Some(token) = renewed_token {
        response.headers_mut().append(
            SET_COOKIE,
            session_cookie_header(
                &token,
                state.config.session_ttl_seconds,
                state.config.cookie_secure,
            ),
        );
    }

    response
}

pub struct CurrentUser(pub AuthUser);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<MaybeUser>()
            .and_then(|maybe| maybe.0.clone())
            .map(CurrentUser)
            .ok_or_else(ApiError::unauthorized)
    }
}

pub struct OptionalUser(pub Option<AuthUser>);

impl FromRequestParts<AppState> for OptionalUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self(
            parts
                .extensions
                .get::<MaybeUser>()
                .and_then(|maybe| maybe.0.clone()),
        ))
    }
}

pub fn session_ttl(config: &Config) -> Duration {
    Duration::from_secs(config.session_ttl_seconds.max(1) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random() {
        let first = generate_token();
        let second = generate_token();
        assert_ne!(first, second);
        assert!(!first.is_empty());
        assert!(!first.contains('='));
    }

    #[test]
    fn cookie_attributes_match_spec() {
        let header = session_cookie_header("token", 100, true);
        let value = header.to_str().unwrap();
        assert!(value.contains("session=token"));
        assert!(value.contains("HttpOnly"));
        assert!(value.contains("SameSite=Lax"));
        assert!(value.contains("Path=/"));
        assert!(value.contains("Max-Age=100"));
        assert!(value.contains("Secure"));
    }

    #[test]
    fn token_is_extracted_from_cookie_header() {
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_static("other=1; session=abc123; theme=dark"),
        );
        assert_eq!(token_from_headers(&headers).as_deref(), Some("abc123"));
    }
}
