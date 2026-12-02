use std::time::Duration;

use rand::Rng;
use redis::{AsyncCommands, Client, aio::ConnectionManager};
use serde::{Serialize, de::DeserializeOwned};

#[derive(Clone)]
pub struct Cache {
    manager: ConnectionManager,
    prefix: String,
    ttl_seconds: u64,
}

impl Cache {
    pub async fn connect(
        url: &str,
        prefix: &str,
        ttl_seconds: u64,
    ) -> Result<Self, redis::RedisError> {
        let client = Client::open(url)?;
        let manager = client.get_connection_manager().await?;
        Ok(Self {
            manager,
            prefix: prefix.to_string(),
            ttl_seconds,
        })
    }

    pub fn ttl(&self) -> Duration {
        Duration::from_secs(self.ttl_seconds)
    }

    pub fn post_key(&self, slug: &str, version: u64) -> String {
        post_key(&self.prefix, slug, version)
    }

    pub fn comments_key(&self, slug: &str, version: u64, page: i64, per_page: i64) -> String {
        comments_key(&self.prefix, slug, version, page, per_page)
    }

    pub fn version_key(&self, slug: &str) -> String {
        version_key(&self.prefix, slug)
    }

    pub async fn version(&self, slug: &str) -> u64 {
        let mut connection = self.manager.clone();
        match connection
            .get::<_, Option<String>>(self.version_key(slug))
            .await
        {
            Ok(Some(value)) => value.parse().unwrap_or(0),
            Ok(None) => 0,
            Err(error) => {
                tracing::warn!(error = %error, slug, "failed to read cache version");
                0
            }
        }
    }

    pub async fn bump_version(&self, slug: &str) {
        let mut connection = self.manager.clone();
        let key = self.version_key(slug);
        let result: redis::RedisResult<i64> = connection.incr(&key, 1).await;
        if let Err(error) = result {
            tracing::warn!(error = %error, slug, "failed to bump cache version");
            return;
        }
        let _: redis::RedisResult<bool> = connection.expire(&key, 7 * 24 * 3600).await;
    }

    pub async fn exists(&self, key: &str) -> bool {
        let mut connection = self.manager.clone();
        match connection.exists(key).await {
            Ok(exists) => exists,
            Err(error) => {
                tracing::warn!(error = %error, key, "cache exists check failed");
                false
            }
        }
    }

    pub async fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let mut connection = self.manager.clone();
        let stored: Option<Vec<u8>> = match connection.get(key).await {
            Ok(value) => value,
            Err(error) => {
                tracing::warn!(error = %error, key, "cache read failed");
                return None;
            }
        };

        match stored {
            None => None,
            Some(bytes) => match serde_json::from_slice(&bytes) {
                Ok(value) => Some(value),
                Err(error) => {
                    tracing::warn!(error = %error, key, "cache value is incompatible");
                    None
                }
            },
        }
    }

    pub async fn set_json<T: Serialize>(&self, key: &str, value: &T) {
        let payload = match serde_json::to_vec(value) {
            Ok(payload) => payload,
            Err(error) => {
                tracing::warn!(error = %error, key, "failed to serialize cache value");
                return;
            }
        };

        let ttl = self.ttl_seconds + rand::thread_rng().gen_range(0..=5);
        let mut connection = self.manager.clone();
        let result: redis::RedisResult<()> = connection.set_ex(key, payload, ttl).await;
        if let Err(error) = result {
            tracing::warn!(error = %error, key, "cache write failed");
        }
    }
}

pub fn post_key(prefix: &str, slug: &str, version: u64) -> String {
    format!("{prefix}:v1:post:{slug}:v{version}")
}

pub fn comments_key(prefix: &str, slug: &str, version: u64, page: i64, per_page: i64) -> String {
    format!("{prefix}:v1:post:{slug}:comments:v{version}:p{page}:n{per_page}")
}

pub fn version_key(prefix: &str, slug: &str) -> String {
    format!("{prefix}:v1:post:{slug}:ver")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_include_prefix_version_and_pagination() {
        assert_eq!(post_key("test", "hello", 3), "test:v1:post:hello:v3");
        assert_eq!(
            comments_key("test", "hello", 3, 2, 50),
            "test:v1:post:hello:comments:v3:p2:n50"
        );
        assert_eq!(version_key("test", "hello"), "test:v1:post:hello:ver");
    }
}
