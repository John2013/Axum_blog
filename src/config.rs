use std::{collections::HashMap, net::SocketAddr, str::FromStr};

use thiserror::Error;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub redis_url: Option<String>,
    pub cache_ttl_seconds: u64,
    pub cache_prefix: String,
    pub bind_addr: SocketAddr,
    pub session_ttl_seconds: i64,
    pub cookie_secure: bool,
    pub public_base_url: String,
    pub cors_allowed_origins: Vec<String>,
    pub trusted_origins: Vec<String>,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("{0} must be set")]
    Missing(&'static str),
    #[error("{name} has an invalid value: {value}")]
    Invalid { name: &'static str, value: String },
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        dotenvy::dotenv().ok();
        Self::from_getter(|key| std::env::var(key).ok())
    }

    pub fn from_pairs(entries: &[(&str, &str)]) -> Result<Self, ConfigError> {
        let map: HashMap<String, String> = entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect();
        Self::from_getter(|key| map.get(key).cloned())
    }

    fn from_getter(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let database_url = get("DATABASE_URL").unwrap_or_default().trim().to_string();
        if database_url.is_empty() {
            return Err(ConfigError::Missing("DATABASE_URL"));
        }

        let bind_addr_raw = get("BIND_ADDR").unwrap_or_else(|| "0.0.0.0:3000".to_string());
        let bind_addr =
            SocketAddr::from_str(bind_addr_raw.trim()).map_err(|_| ConfigError::Invalid {
                name: "BIND_ADDR",
                value: bind_addr_raw.clone(),
            })?;

        let session_ttl_hours =
            parse_integer(get("SESSION_TTL_HOURS"), 720, "SESSION_TTL_HOURS", 1)?;
        let cache_ttl_seconds =
            parse_integer(get("CACHE_TTL_SECONDS"), 30, "CACHE_TTL_SECONDS", 1)?;
        let cookie_secure = parse_bool(get("COOKIE_SECURE"), false, "COOKIE_SECURE")?;

        let public_base_url = get("PUBLIC_BASE_URL")
            .unwrap_or_else(|| "http://localhost:3000".to_string())
            .trim()
            .trim_end_matches('/')
            .to_string();

        let cors_allowed_origins = split_origins(get("CORS_ALLOWED_ORIGINS"));

        let mut trusted_origins = Vec::new();
        if !public_base_url.is_empty() {
            trusted_origins.push(public_base_url.clone());
        }
        for origin in &cors_allowed_origins {
            if !trusted_origins.contains(origin) {
                trusted_origins.push(origin.clone());
            }
        }

        let cache_prefix = get("CACHE_PREFIX")
            .unwrap_or_else(|| "blog".to_string())
            .trim()
            .to_string();
        let cache_prefix = if cache_prefix.is_empty() {
            "blog".to_string()
        } else {
            cache_prefix
        };

        let redis_url = get("REDIS_URL")
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        Ok(Self {
            database_url,
            redis_url,
            cache_ttl_seconds,
            cache_prefix,
            bind_addr,
            session_ttl_seconds: session_ttl_hours as i64 * 3600,
            cookie_secure,
            public_base_url,
            cors_allowed_origins,
            trusted_origins,
        })
    }

    pub fn is_trusted_origin(&self, origin: &str) -> bool {
        let normalized = origin.trim().trim_end_matches('/');
        self.trusted_origins.iter().any(|item| item == normalized)
    }
}

fn parse_integer(
    value: Option<String>,
    default: u64,
    name: &'static str,
    min: u64,
) -> Result<u64, ConfigError> {
    match value {
        None => Ok(default),
        Some(raw) => {
            let trimmed = raw.trim();
            let parsed = trimmed.parse::<u64>().map_err(|_| ConfigError::Invalid {
                name,
                value: raw.clone(),
            })?;
            if parsed < min {
                return Err(ConfigError::Invalid { name, value: raw });
            }
            Ok(parsed)
        }
    }
}

fn parse_bool(
    value: Option<String>,
    default: bool,
    name: &'static str,
) -> Result<bool, ConfigError> {
    match value {
        None => Ok(default),
        Some(raw) => match raw.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Ok(true),
            "false" | "0" | "no" | "off" => Ok(false),
            _ => Err(ConfigError::Invalid { name, value: raw }),
        },
    }
}

fn split_origins(value: Option<String>) -> Vec<String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(|item| item.trim().trim_end_matches('/').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_with(entries: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_pairs(entries)
    }

    #[test]
    fn database_url_is_required() {
        let error = config_with(&[]).expect_err("database url must be required");
        assert!(matches!(error, ConfigError::Missing("DATABASE_URL")));
    }

    #[test]
    fn defaults_are_applied() {
        let config = config_with(&[("DATABASE_URL", "postgres://postgres:1@localhost/rust_blog")])
            .expect("valid config");

        assert_eq!(config.bind_addr.to_string(), "0.0.0.0:3000");
        assert_eq!(config.session_ttl_seconds, 720 * 3600);
        assert_eq!(config.cache_ttl_seconds, 30);
        assert_eq!(config.cache_prefix, "blog");
        assert!(!config.cookie_secure);
        assert_eq!(config.public_base_url, "http://localhost:3000");
        assert!(config.redis_url.is_none());
        assert!(config.is_trusted_origin("http://localhost:3000"));
    }

    #[test]
    fn empty_redis_url_disables_cache() {
        let config = config_with(&[
            ("DATABASE_URL", "postgres://localhost/db"),
            ("REDIS_URL", "   "),
        ])
        .expect("valid config");
        assert!(config.redis_url.is_none());
    }

    #[test]
    fn cors_origins_are_parsed_and_trusted() {
        let config = config_with(&[
            ("DATABASE_URL", "postgres://localhost/db"),
            (
                "CORS_ALLOWED_ORIGINS",
                "http://localhost:5173/, https://blog.example",
            ),
        ])
        .expect("valid config");

        assert_eq!(
            config.cors_allowed_origins,
            vec![
                "http://localhost:5173".to_string(),
                "https://blog.example".to_string()
            ]
        );
        assert!(config.is_trusted_origin("http://localhost:5173"));
        assert!(config.is_trusted_origin("https://blog.example/"));
        assert!(!config.is_trusted_origin("https://evil.example"));
    }

    #[test]
    fn invalid_values_are_rejected() {
        assert!(matches!(
            config_with(&[
                ("DATABASE_URL", "postgres://localhost/db"),
                ("BIND_ADDR", "nope")
            ]),
            Err(ConfigError::Invalid {
                name: "BIND_ADDR",
                ..
            })
        ));
        assert!(matches!(
            config_with(&[
                ("DATABASE_URL", "postgres://localhost/db"),
                ("COOKIE_SECURE", "maybe")
            ]),
            Err(ConfigError::Invalid {
                name: "COOKIE_SECURE",
                ..
            })
        ));
        assert!(matches!(
            config_with(&[
                ("DATABASE_URL", "postgres://localhost/db"),
                ("CACHE_TTL_SECONDS", "0")
            ]),
            Err(ConfigError::Invalid {
                name: "CACHE_TTL_SECONDS",
                ..
            })
        ));
    }
}
