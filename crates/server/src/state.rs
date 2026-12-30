//! What every request handler can reach.

use std::time::Duration;

use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::{config::Config, error::ApiError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
}

impl AppState {
    pub async fn connect(config: &Config) -> Result<Self, ApiError> {
        let db = PgPoolOptions::new()
            .acquire_timeout(CONNECT_TIMEOUT)
            .connect(&config.database_url)
            .await?;
        let redis = connect_redis(&config.redis_url).await?;
        Ok(Self { db, redis })
    }

    pub async fn check(&self) -> Result<(), ApiError> {
        sqlx::query("SELECT 1").execute(&self.db).await?;
        let mut redis = self.redis.clone();
        redis::cmd("PING").query_async::<()>(&mut redis).await?;
        Ok(())
    }
}

pub async fn connect_redis(url: &str) -> Result<ConnectionManager, ApiError> {
    let settings = ConnectionManagerConfig::new()
        .set_connection_timeout(Some(CONNECT_TIMEOUT))
        .set_response_timeout(Some(CONNECT_TIMEOUT));
    let client = redis::Client::open(url)?;
    Ok(ConnectionManager::new_with_config(client, settings).await?)
}
