use axum::{
    Json,
    extract::State,
    http::{
        HeaderMap, StatusCode,
        header::{SET_COOKIE, USER_AGENT},
    },
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    error::{ApiError, ApiJson, ApiResult},
    models::UserDto,
    state::AppState,
    validation::{normalize_email, normalize_username, validate_password},
};

use super::{
    password::{hash_password, verify_password},
    session::{
        CurrentUser, clear_session_cookie_header, create_session, delete_session,
        session_cookie_header, token_from_headers,
    },
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub login: String,
    pub password: String,
}

#[derive(Debug, sqlx::FromRow)]
struct UserRow {
    id: i64,
    username: String,
    email: String,
    created_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct LoginRow {
    id: i64,
    username: String,
    email: String,
    password_hash: String,
    created_at: DateTime<Utc>,
}

fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
}

fn insert_user_error(error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(database_error) = &error
        && database_error.code().as_deref() == Some("23505")
    {
        return ApiError::conflict("username or email is already in use");
    }
    ApiError::internal(error)
}

#[utoipa::path(
    post,
    path = "/api/auth/register",
    request_body = RegisterRequest,
    responses(
        (status = 201, body = UserDto),
        (status = 409, description = "username or email is already in use"),
        (status = 422, description = "validation failed")
    ),
    tag = "auth"
)]
pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiJson(payload): ApiJson<RegisterRequest>,
) -> ApiResult<Response> {
    let username =
        normalize_username(&payload.username).map_err(|error| ApiError::validation(vec![error]))?;
    let email =
        normalize_email(&payload.email).map_err(|error| ApiError::validation(vec![error]))?;
    validate_password(&payload.password).map_err(|error| ApiError::validation(vec![error]))?;

    let password_hash = hash_password(payload.password).await?;

    let user = sqlx::query_as::<_, UserRow>(
        "INSERT INTO users (username, email, password_hash)
         VALUES ($1, $2, $3)
         RETURNING id, username, email, created_at",
    )
    .bind(&username)
    .bind(&email)
    .bind(password_hash)
    .fetch_one(&state.pool)
    .await
    .map_err(insert_user_error)?;

    let token = create_session(
        &state.pool,
        user.id,
        user_agent(&headers),
        state.config.session_ttl_seconds,
    )
    .await?;

    let mut response = (
        StatusCode::CREATED,
        Json(UserDto {
            id: user.id,
            username: user.username,
            email: user.email,
            created_at: user.created_at,
        }),
    )
        .into_response();
    response.headers_mut().insert(
        SET_COOKIE,
        session_cookie_header(
            &token,
            state.config.session_ttl_seconds,
            state.config.cookie_secure,
        ),
    );

    Ok(response)
}

#[utoipa::path(
    post,
    path = "/api/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, body = UserDto),
        (status = 401, description = "invalid credentials"),
        (status = 422, description = "validation failed")
    ),
    tag = "auth"
)]
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiJson(payload): ApiJson<LoginRequest>,
) -> ApiResult<Response> {
    let login = payload.login.trim().to_ascii_lowercase();
    if login.is_empty() {
        return Err(ApiError::validation(vec![crate::error::FieldError::new(
            "login",
            "must not be empty",
        )]));
    }

    let user = sqlx::query_as::<_, LoginRow>(
        "SELECT id, username, email, password_hash, created_at
         FROM users
         WHERE username = $1 OR email = $1
         LIMIT 1",
    )
    .bind(&login)
    .fetch_optional(&state.pool)
    .await?;

    let Some(user) = user else {
        return Err(ApiError::unauthorized());
    };

    if !verify_password(payload.password, user.password_hash).await {
        return Err(ApiError::unauthorized());
    }

    let token = create_session(
        &state.pool,
        user.id,
        user_agent(&headers),
        state.config.session_ttl_seconds,
    )
    .await?;

    let mut response = Json(UserDto {
        id: user.id,
        username: user.username,
        email: user.email,
        created_at: user.created_at,
    })
    .into_response();
    response.headers_mut().insert(
        SET_COOKIE,
        session_cookie_header(
            &token,
            state.config.session_ttl_seconds,
            state.config.cookie_secure,
        ),
    );

    Ok(response)
}

#[utoipa::path(
    post,
    path = "/api/auth/logout",
    responses((status = 204, description = "session ended")),
    tag = "auth"
)]
pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(token) = token_from_headers(&headers)
        && let Err(error) = delete_session(&state.pool, &token).await
    {
        tracing::warn!(error = ?error, "failed to delete session during logout");
    }

    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        SET_COOKIE,
        clear_session_cookie_header(state.config.cookie_secure),
    );
    Ok(response)
}

#[utoipa::path(
    get,
    path = "/api/auth/me",
    responses(
        (status = 200, body = UserDto),
        (status = 401, description = "authentication required")
    ),
    tag = "auth"
)]
pub async fn me(user: CurrentUser) -> Json<UserDto> {
    Json(user.0.into())
}
