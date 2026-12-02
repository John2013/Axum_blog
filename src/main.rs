use std::time::Duration;

use rust_blog::{
    auth::session::cleanup_expired_sessions, cache::Cache, config::Config, db,
    routes::build_router, state::AppState,
};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env().unwrap_or_else(|error| {
        eprintln!("configuration error: {error}");
        std::process::exit(1);
    });

    let pool = db::connect(&config.database_url)
        .await
        .unwrap_or_else(|error| {
            eprintln!("failed to connect to PostgreSQL: {error}");
            std::process::exit(1);
        });

    db::migrate(&pool).await.unwrap_or_else(|error| {
        eprintln!("failed to run migrations: {error}");
        std::process::exit(1);
    });

    let cache = match config.redis_url.as_deref() {
        Some(url) => {
            match Cache::connect(url, &config.cache_prefix, config.cache_ttl_seconds).await {
                Ok(cache) => {
                    info!(redis_url = url, "connected to Redis cache");
                    Some(cache)
                }
                Err(error) => {
                    warn!(error = %error, "Redis unavailable; continuing without cache");
                    None
                }
            }
        }
        None => {
            info!("REDIS_URL is not set; cache disabled");
            None
        }
    };

    let bind_addr = config.bind_addr;
    let state = AppState::new(pool.clone(), config, cache);

    let cleanup_pool = pool.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(3600));
        interval.tick().await;
        loop {
            interval.tick().await;
            match cleanup_expired_sessions(&cleanup_pool).await {
                Ok(removed) if removed > 0 => {
                    info!(removed, "expired sessions removed");
                }
                Ok(_) => {}
                Err(error) => warn!(error = %error, "session cleanup failed"),
            }
        }
    });

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(bind_addr)
        .await
        .unwrap_or_else(|error| {
            eprintln!("failed to bind {bind_addr}: {error}");
            std::process::exit(1);
        });

    info!(%bind_addr, "blog API listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap_or_else(|error| {
            eprintln!("server error: {error}");
            std::process::exit(1);
        });

    pool.close().await;
    info!("server stopped");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            warn!(error = %error, "failed to install Ctrl+C handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => warn!(error = %error, "failed to install SIGTERM handler"),
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("shutdown signal received");
}
