use std::sync::Arc;

use sqlx::PgPool;
use tokio::sync::broadcast;

use crate::{cache::Cache, config::Config, events::CommentEvent};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub cache: Option<Cache>,
    pub events: broadcast::Sender<CommentEvent>,
}

impl AppState {
    pub fn new(pool: PgPool, config: Config, cache: Option<Cache>) -> Self {
        let (events, _) = broadcast::channel(1024);
        Self {
            pool,
            config: Arc::new(config),
            cache,
            events,
        }
    }
}
