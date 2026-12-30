//! The FaceOff server: one program, split into modules.

pub mod auth;
pub mod config;
pub mod energy;
pub mod error;
pub mod friends;
pub mod matches;
pub mod matchmaking;
pub mod messages;
pub mod push;
pub mod realtime;
pub mod safety;
pub mod state;
pub mod users;
pub mod video;

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;

use crate::{error::ApiError, state::AppState};

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .with_state(state)
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

/// For the load balancer: this process can reach Postgres and Redis.
async fn health(State(state): State<AppState>) -> Result<Json<Health>, ApiError> {
    state.check().await?;
    Ok(Json(Health { status: "ok" }))
}
