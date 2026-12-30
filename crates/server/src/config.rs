//! Settings, read from the environment once at startup.

use std::{fmt, net::SocketAddr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Production,
}

#[derive(Clone)]
pub struct Config {
    pub app_env: AppEnv,
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub redis_url: String,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} is not set")]
    Missing(&'static str),
    /// Names the setting but not its value, which may be a secret.
    #[error("{0} is not valid")]
    Invalid(&'static str),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    pub fn from_lookup(
        lookup: impl Fn(&'static str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let required = |name| {
            lookup(name)
                .filter(|value| !value.trim().is_empty())
                .ok_or(ConfigError::Missing(name))
        };
        // No default: a server must never guess that it is not in production.
        let app_env = match required("APP_ENV")?.as_str() {
            "development" => AppEnv::Development,
            "production" => AppEnv::Production,
            _ => return Err(ConfigError::Invalid("APP_ENV")),
        };
        Ok(Self {
            app_env,
            bind_addr: required("BIND_ADDR")?
                .parse()
                .map_err(|_| ConfigError::Invalid("BIND_ADDR"))?,
            database_url: required("DATABASE_URL")?,
            redis_url: required("REDIS_URL")?,
        })
    }
}

/// The URLs hold passwords, so they are left out.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("app_env", &self.app_env)
            .field("bind_addr", &self.bind_addr)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid(name: &'static str) -> Option<String> {
        let value = match name {
            "APP_ENV" => "production",
            "BIND_ADDR" => "0.0.0.0:8080",
            "DATABASE_URL" => "postgres://user:hunter2@db/faceoff",
            "REDIS_URL" => "redis://:hunter2@cache",
            _ => return None,
        };
        Some(value.to_owned())
    }

    #[test]
    fn reads_every_setting() {
        let config = Config::from_lookup(valid).unwrap();
        assert_eq!(config.app_env, AppEnv::Production);
        assert_eq!(config.bind_addr.port(), 8080);
    }

    #[test]
    fn refuses_a_missing_or_empty_setting() {
        for name in ["APP_ENV", "BIND_ADDR", "DATABASE_URL", "REDIS_URL"] {
            for replacement in [None, Some(" ".to_owned())] {
                let result = Config::from_lookup(|n| {
                    if n == name {
                        replacement.clone()
                    } else {
                        valid(n)
                    }
                });
                assert_eq!(result.unwrap_err(), ConfigError::Missing(name));
            }
        }
    }

    #[test]
    fn refuses_an_unknown_environment() {
        let result = Config::from_lookup(|n| {
            if n == "APP_ENV" {
                Some("prod".to_owned())
            } else {
                valid(n)
            }
        });
        assert_eq!(result.unwrap_err(), ConfigError::Invalid("APP_ENV"));
    }

    #[test]
    fn debug_output_hides_passwords() {
        let config = Config::from_lookup(valid).unwrap();
        assert!(!format!("{config:?}").contains("hunter2"));
    }
}
