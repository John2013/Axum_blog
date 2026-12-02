use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Rust Blog API",
        version = "0.1.0",
        description = "Blog API with sessions, posts, tags, comments and SSE updates"
    ),
    paths(
        crate::auth::handlers::register,
        crate::auth::handlers::login,
        crate::auth::handlers::logout,
        crate::auth::handlers::me,
        crate::posts::handlers::list_posts,
        crate::posts::handlers::create_post,
        crate::posts::handlers::get_post,
        crate::posts::handlers::update_post,
        crate::posts::handlers::delete_post,
        crate::tags::handlers::list_tags,
        crate::comments::handlers::list_comments,
        crate::comments::handlers::create_comment,
        crate::comments::handlers::update_comment,
        crate::comments::handlers::delete_comment,
        crate::stream::stream_comments,
        crate::routes::healthz,
        crate::routes::readyz
    ),
    components(schemas(
        crate::auth::handlers::RegisterRequest,
        crate::auth::handlers::LoginRequest,
        crate::models::AuthorDto,
        crate::models::TagDto,
        crate::models::UserDto,
        crate::posts::dto::CreatePostRequest,
        crate::posts::dto::UpdatePostRequest,
        crate::posts::dto::PostDto,
        crate::posts::dto::PostStatus,
        crate::tags::dto::TagCountDto,
        crate::comments::dto::CommentDto,
        crate::comments::dto::CreateCommentRequest,
        crate::comments::dto::UpdateCommentRequest,
        crate::error::FieldError
    ))
)]
pub struct ApiDoc;
