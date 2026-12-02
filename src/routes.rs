use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{
        HeaderName, HeaderValue, Method, StatusCode,
        header::{ACCEPT, CONTENT_TYPE, ORIGIN},
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    trace::TraceLayer,
};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    auth::{handlers as auth_handlers, session::session_middleware},
    comments::handlers as comment_handlers,
    config::Config,
    error::{ApiError, not_found_handler},
    openapi::ApiDoc,
    posts::handlers as post_handlers,
    state::AppState,
    stream,
    tags::handlers as tag_handlers,
};

#[utoipa::path(
    get,
    path = "/healthz",
    responses((status = 200, description = "service is alive")),
    tag = "system"
)]
pub async fn healthz() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({ "status": "ok" })))
}

#[utoipa::path(
    get,
    path = "/readyz",
    responses(
        (status = 200, description = "database is reachable"),
        (status = 503, description = "database is unavailable")
    ),
    tag = "system"
)]
pub async fn readyz(State(state): State<AppState>) -> Response {
    match sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await
    {
        Ok(_) => (StatusCode::OK, Json(serde_json::json!({ "status": "ok" }))).into_response(),
        Err(error) => {
            tracing::warn!(error = %error, "readiness check failed");
            ApiError::unavailable("database is unavailable").into_response()
        }
    }
}

async fn csrf_origin_check(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method().clone();
    if matches!(method, Method::POST | Method::PATCH | Method::DELETE)
        && let Some(origin) = request.headers().get(ORIGIN)
    {
        let origin = origin.to_str().unwrap_or_default();
        if !state.config.is_trusted_origin(origin) {
            return ApiError::forbidden("origin is not allowed").into_response();
        }
    }
    next.run(request).await
}

fn cors_layer(config: &Config) -> CorsLayer {
    let origins: Vec<HeaderValue> = config
        .trusted_origins
        .iter()
        .filter_map(|origin| HeaderValue::from_str(origin).ok())
        .collect();

    CorsLayer::new()
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            ACCEPT,
            CONTENT_TYPE,
            HeaderName::from_static("x-requested-with"),
        ])
        .allow_origin(AllowOrigin::list(origins))
}

pub fn build_router(state: AppState) -> Router {
    let cors = cors_layer(&state.config);

    let api = Router::new()
        .route("/api/auth/register", post(auth_handlers::register))
        .route("/api/auth/login", post(auth_handlers::login))
        .route("/api/auth/logout", post(auth_handlers::logout))
        .route("/api/auth/me", get(auth_handlers::me))
        .route(
            "/api/posts",
            get(post_handlers::list_posts).post(post_handlers::create_post),
        )
        .route(
            "/api/posts/{slug}",
            get(post_handlers::get_post)
                .patch(post_handlers::update_post)
                .delete(post_handlers::delete_post),
        )
        .route(
            "/api/posts/{slug}/comments",
            get(comment_handlers::list_comments).post(comment_handlers::create_comment),
        )
        .route(
            "/api/posts/{slug}/comments/events",
            get(stream::stream_comments),
        )
        .route(
            "/api/comments/{id}",
            patch(comment_handlers::update_comment).delete(comment_handlers::delete_comment),
        )
        .route("/api/tags", get(tag_handlers::list_tags))
        .fallback(not_found_handler)
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            csrf_origin_check,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            session_middleware,
        ));

    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .merge(api)
        .with_state(state);

    app.merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
}
