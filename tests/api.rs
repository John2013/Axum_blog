use std::time::Duration;

use axum::{
    Router,
    body::Body,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CONTENT_TYPE, COOKIE, LOCATION, ORIGIN, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

use rust_blog::{
    build_router, cache::Cache, config::Config, posts::slug::random_hex, state::AppState,
};

fn config(prefix: &str) -> Config {
    Config::from_pairs(&[
        (
            "DATABASE_URL",
            "postgres://postgres:1@localhost:55432/rust_blog",
        ),
        ("CACHE_PREFIX", prefix),
        ("PUBLIC_BASE_URL", "http://localhost:3000"),
        ("CORS_ALLOWED_ORIGINS", "http://localhost:5173"),
        ("COOKIE_SECURE", "false"),
    ])
    .expect("test config")
}

fn make_app(pool: PgPool, prefix: &str, cache: Option<Cache>) -> Router {
    build_router(AppState::new(pool, config(prefix), cache))
}

fn parse_body(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap_or(Value::Null)
}

async fn request(
    app: &Router,
    method: Method,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header(COOKIE, cookie);
    }
    let body = match body {
        Some(value) => {
            builder = builder.header(CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&value).expect("json body"))
        }
        None => Body::empty(),
    };

    let response = app
        .clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, headers, parse_body(&bytes))
}

async fn raw_request(
    app: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Body,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes()
        .to_vec();
    (status, headers, bytes)
}

fn first_cookie(headers: &HeaderMap) -> String {
    headers
        .get_all(SET_COOKIE)
        .iter()
        .find_map(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .unwrap_or_default()
        .to_string()
}

async fn register(app: &Router, username: &str) -> String {
    let (status, headers, body) = request(
        app,
        Method::POST,
        "/api/auth/register",
        None,
        Some(json!({
            "username": username,
            "email": format!("{username}@example.com"),
            "password": "password123",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "register failed: {body}");
    first_cookie(&headers)
}

async fn create_post(
    app: &Router,
    cookie: &str,
    title: &str,
    status: &str,
    tags: Vec<&str>,
) -> Value {
    let (status, headers, body) = request(
        app,
        Method::POST,
        "/api/posts",
        Some(cookie),
        Some(json!({
            "title": title,
            "body": "Post body",
            "status": status,
            "tags": tags,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create post failed: {body}");
    assert!(headers.contains_key(LOCATION));
    body
}

#[sqlx::test(migrations = "./migrations")]
async fn health_openapi_and_swagger(pool: PgPool) {
    let app = make_app(pool, "health", None);

    let (status, _, body) = request(&app, Method::GET, "/healthz", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    let (status, _, body) = request(&app, Method::GET, "/readyz", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    let (status, _, bytes) = raw_request(
        &app,
        Method::GET,
        "/api-docs/openapi.json",
        &[],
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let document = String::from_utf8(bytes).expect("openapi json");
    assert!(document.contains("/api/auth/login"));
    assert!(document.contains("/api/posts"));

    let (status, _, _) = raw_request(&app, Method::GET, "/swagger-ui", &[], Body::empty()).await;
    assert!(status.is_success() || status.is_redirection());

    let (status, _, body) = request(&app, Method::GET, "/api/unknown", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
}

#[sqlx::test(migrations = "./migrations")]
async fn auth_flow_and_session_persistence(pool: PgPool) {
    let app = make_app(pool.clone(), "auth", None);

    let (status, headers, body) = request(
        &app,
        Method::POST,
        "/api/auth/register",
        None,
        Some(json!({
            "username": "Alice",
            "email": "Alice@Example.com",
            "password": "password123",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["username"], "alice");
    assert_eq!(body["email"], "alice@example.com");
    assert!(body.get("password").is_none());
    assert!(body.get("password_hash").is_none());

    let cookie = first_cookie(&headers);
    let set_cookie = headers
        .get(SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/"));
    assert!(set_cookie.contains("Max-Age="));

    let (status, _, body) = request(
        &app,
        Method::POST,
        "/api/auth/register",
        None,
        Some(json!({
            "username": "alice",
            "email": "other@example.com",
            "password": "password123",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["error"]["code"], "conflict");

    let (status, _, body) = request(&app, Method::GET, "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["username"], "alice");
    assert_eq!(body["email"], "alice@example.com");

    let rebuilt = make_app(pool.clone(), "auth-rebuilt", None);
    let (status, _, _) = request(&rebuilt, Method::GET, "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "session must survive router rebuild"
    );

    let (status, _, _) = request(&app, Method::POST, "/api/auth/logout", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, _) = request(&app, Method::GET, "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, login_headers, body) = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({
            "login": "ALICE@EXAMPLE.COM",
            "password": "password123",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let login_cookie = first_cookie(&login_headers);
    assert!(
        !login_cookie.is_empty(),
        "login must issue a session cookie"
    );

    let (status, _, _) =
        request(&app, Method::GET, "/api/auth/me", Some(&login_cookie), None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _, _) = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({
            "login": "alice",
            "password": "wrong-password",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn post_lifecycle_visibility_tags_and_ownership(pool: PgPool) {
    let app = make_app(pool, "posts", None);
    let author = register(&app, "author").await;
    let other = register(&app, "other").await;

    let post = create_post(
        &app,
        &author,
        "Привет, мир",
        "draft",
        vec!["Rust", "Backend"],
    )
    .await;
    assert_eq!(post["status"], "draft");
    assert!(post["published_at"].is_null());
    assert!(
        post["slug"]
            .as_str()
            .unwrap()
            .chars()
            .all(|character| character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '-')
    );
    assert_eq!(post["tags"].as_array().unwrap().len(), 2);
    let slug = post["slug"].as_str().unwrap().to_string();
    let uri = format!("/api/posts/{slug}");

    let (status, _, _) = request(&app, Method::GET, &uri, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, body) = request(&app, Method::GET, &uri, Some(&author), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, _, body) = request(&app, Method::GET, "/api/posts", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 0);

    let (status, _, body) = request(
        &app,
        Method::PATCH,
        &uri,
        Some(&author),
        Some(json!({ "status": "published" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "published");
    assert!(body["published_at"].is_string());

    let (status, _, body) = request(&app, Method::GET, "/api/posts", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["slug"], slug);

    let (status, _, _) = request(
        &app,
        Method::PATCH,
        &uri,
        Some(&other),
        Some(json!({ "title": "hijacked" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, body) = request(
        &app,
        Method::PATCH,
        &uri,
        Some(&author),
        Some(json!({ "slug": "new-slug" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "validation_failed");

    let (status, _, body) = request(&app, Method::GET, "/api/posts?tag=rust", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);

    let (status, _, body) = request(&app, Method::GET, "/api/posts?tag=missing", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 0);

    let (status, _, body) = request(&app, Method::GET, "/api/tags", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 2);
    let rust_tag = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tag| tag["slug"] == "rust")
        .expect("rust tag");
    assert_eq!(rust_tag["post_count"], 1);

    let (status, _, _) = request(&app, Method::DELETE, &uri, Some(&other), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = request(&app, Method::DELETE, &uri, Some(&author), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, _) = request(&app, Method::GET, &uri, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, body) = request(&app, Method::GET, "/api/tags", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 0, "orphan tags must be removed");
}

#[sqlx::test(migrations = "./migrations")]
async fn comment_permissions_and_lifecycle(pool: PgPool) {
    let app = make_app(pool, "comments", None);
    let author = register(&app, "postauthor").await;
    let commenter = register(&app, "commenter").await;
    let stranger = register(&app, "stranger").await;

    let post = create_post(&app, &author, "Comments", "published", vec![]).await;
    let slug = post["slug"].as_str().unwrap().to_string();
    let comments_uri = format!("/api/posts/{slug}/comments");

    let (status, _, body) = request(
        &app,
        Method::POST,
        &comments_uri,
        Some(&commenter),
        Some(json!({ "body": "First!" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let comment_id = body["id"].as_i64().expect("comment id");
    assert_eq!(body["author"]["username"], "commenter");
    assert_eq!(body["post_slug"], slug);
    assert!(body.get("email").is_none());

    let (status, _, body) = request(&app, Method::GET, &comments_uri, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["body"], "First!");

    let (status, _, _) = request(
        &app,
        Method::PATCH,
        &format!("/api/comments/{comment_id}"),
        Some(&stranger),
        Some(json!({ "body": "hijack" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, body) = request(
        &app,
        Method::PATCH,
        &format!("/api/comments/{comment_id}"),
        Some(&commenter),
        Some(json!({ "body": "Edited" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["body"], "Edited");

    let (status, _, _) = request(
        &app,
        Method::DELETE,
        &format!("/api/comments/{comment_id}"),
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = request(
        &app,
        Method::DELETE,
        &format!("/api/comments/{comment_id}"),
        Some(&author),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, body) = request(&app, Method::GET, &comments_uri, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 0);

    let draft = create_post(&app, &author, "Draft", "draft", vec![]).await;
    let draft_comments = format!("/api/posts/{}/comments", draft["slug"].as_str().unwrap());
    let (status, _, _) = request(
        &app,
        Method::POST,
        &draft_comments,
        Some(&commenter),
        Some(json!({ "body": "nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "./migrations")]
async fn error_contract_content_type_and_limits(pool: PgPool) {
    let app = make_app(pool, "errors", None);

    let (status, _, bytes) = raw_request(
        &app,
        Method::POST,
        "/api/auth/login",
        &[("content-type", "application/json")],
        Body::from("{"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(parse_body(&bytes)["error"]["code"], "bad_request");

    let (status, _, bytes) = raw_request(
        &app,
        Method::POST,
        "/api/auth/login",
        &[("content-type", "text/plain")],
        Body::from("hello"),
    )
    .await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(
        parse_body(&bytes)["error"]["code"],
        "unsupported_media_type"
    );

    let (status, _, body) = request(&app, Method::GET, "/api/posts?per_page=101", None, None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "validation_failed");
    assert!(body["error"]["details"].is_array());

    let oversized = format!(
        "{{\"login\":\"a\",\"password\":\"b\",\"padding\":\"{}\"}}",
        "x".repeat(1024 * 1024 + 10)
    );
    let (status, _, bytes) = raw_request(
        &app,
        Method::POST,
        "/api/auth/login",
        &[("content-type", "application/json")],
        Body::from(oversized),
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(parse_body(&bytes)["error"]["code"], "payload_too_large");
}

#[sqlx::test(migrations = "./migrations")]
async fn cors_and_origin_protection(pool: PgPool) {
    let app = make_app(pool, "cors", None);

    let (status, _, body) = request_with_origin(
        &app,
        Method::POST,
        "/api/auth/login",
        "https://evil.example",
        Some(json!({ "login": "a", "password": "b" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "forbidden");

    let (status, headers, _) = raw_request(
        &app,
        Method::OPTIONS,
        "/api/auth/login",
        &[
            ("origin", "http://localhost:5173"),
            ("access-control-request-method", "POST"),
        ],
        Body::empty(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers
            .get("access-control-allow-origin")
            .and_then(|value| value.to_str().ok()),
        Some("http://localhost:5173")
    );
    assert_eq!(
        headers
            .get("access-control-allow-credentials")
            .and_then(|value| value.to_str().ok()),
        Some("true")
    );

    let (_, headers, _) = raw_request(
        &app,
        Method::OPTIONS,
        "/api/auth/login",
        &[
            ("origin", "https://evil.example"),
            ("access-control-request-method", "POST"),
        ],
        Body::empty(),
    )
    .await;
    assert!(headers.get("access-control-allow-origin").is_none());

    let (status, _, _) = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({ "login": "nobody", "password": "wrongpassword" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

async fn request_with_origin(
    app: &Router,
    method: Method,
    uri: &str,
    origin: &str,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let bytes = serde_json::to_vec(&body.unwrap_or(Value::Null)).expect("json");
    let (status, headers, bytes) = raw_request(
        app,
        method,
        uri,
        &[
            ("content-type", "application/json"),
            (ORIGIN.as_str(), origin),
        ],
        Body::from(bytes),
    )
    .await;
    (status, headers, parse_body(&bytes))
}

#[sqlx::test(migrations = "./migrations")]
async fn comment_stream_delivers_events(pool: PgPool) {
    let state = AppState::new(pool, config("sse"), None);
    let app = build_router(state);
    let author = register(&app, "stream-author").await;
    let post = create_post(&app, &author, "Streaming", "published", vec![]).await;
    let slug = post["slug"].as_str().unwrap().to_string();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test server");
    let address = listener.local_addr().expect("local address");
    let server = app.clone();
    tokio::spawn(async move {
        let _ = axum::serve(listener, server).await;
    });

    let client = reqwest::Client::new();
    let mut response = client
        .get(format!("http://{address}/api/posts/{slug}/comments/events"))
        .send()
        .await
        .expect("sse response");
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .contains("text/event-stream")
    );

    let (status, _, _) = request(
        &app,
        Method::POST,
        &format!("/api/posts/{slug}/comments"),
        Some(&author),
        Some(json!({ "body": "live comment" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let mut collected = String::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_secs(3), response.chunk()).await {
            Ok(Ok(Some(chunk))) => {
                collected.push_str(&String::from_utf8_lossy(&chunk));
                if collected.contains("comment.created") {
                    break;
                }
            }
            Ok(Ok(None)) | Err(_) => break,
            Ok(Err(error)) => panic!("sse read failed: {error}"),
        }
    }
    assert!(
        collected.contains("comment.created"),
        "expected comment.created in stream, got: {collected}"
    );
    assert!(collected.contains("live comment"));
}

#[sqlx::test(migrations = "./migrations")]
async fn redis_cache_hits_and_invalidation(pool: PgPool) {
    let Ok(redis_url) = std::env::var("REDIS_URL") else {
        return;
    };
    let prefix = format!("test-{}", random_hex(4));
    let cache = Cache::connect(&redis_url, &prefix, 30)
        .await
        .expect("redis cache");
    let app = make_app(pool, "cache", Some(cache.clone()));
    let author = register(&app, "cache-author").await;
    let post = create_post(&app, &author, "Cached", "published", vec!["cache"]).await;
    let slug = post["slug"].as_str().unwrap().to_string();
    let uri = format!("/api/posts/{slug}");

    let version_before = cache.version(&slug).await;
    let post_key = cache.post_key(&slug, version_before);
    assert!(!cache.exists(&post_key).await);

    let (status, _, body) = request(&app, Method::GET, &uri, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["title"], "Cached");
    assert!(cache.exists(&post_key).await, "post must be cached");

    let version_after_create = cache.version(&slug).await;
    let (status, _, body) = request(
        &app,
        Method::PATCH,
        &uri,
        Some(&author),
        Some(json!({ "title": "Updated" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(cache.version(&slug).await > version_after_create);

    let (status, _, body) = request(&app, Method::GET, &uri, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["title"], "Updated");

    let comments_uri = format!("/api/posts/{slug}/comments");
    let version = cache.version(&slug).await;
    let comments_key = cache.comments_key(&slug, version, 1, 20);
    let (status, _, _) = request(&app, Method::GET, &comments_uri, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        cache.exists(&comments_key).await,
        "comment page must be cached"
    );

    let (status, _, _) = request(
        &app,
        Method::POST,
        &comments_uri,
        Some(&author),
        Some(json!({ "body": "cached comment" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(cache.version(&slug).await > version);

    let (status, _, body) = request(&app, Method::GET, &comments_uri, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["body"], "cached comment");
}
