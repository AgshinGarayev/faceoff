//! Errors as the app sees them: `{ "error": { "code": "…", "message": "…" } }`.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("redis: {0}")]
    Redis(#[from] redis::RedisError),
}

#[derive(Serialize)]
struct Body {
    error: Detail,
}

#[derive(Serialize)]
struct Detail {
    code: &'static str,
    message: &'static str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // The cause goes to the log only, never to the app.
        tracing::error!(error = %self, "request failed");
        let error = Detail {
            code: "unavailable",
            message: "Something went wrong. Try again.",
        };
        (StatusCode::SERVICE_UNAVAILABLE, Json(Body { error })).into_response()
    }
}
