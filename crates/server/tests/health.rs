// The `allow-unwrap-in-tests` setting does not reach helpers in these files.
#![allow(clippy::unwrap_used)]

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use server::{
    router,
    state::{AppState, connect_redis},
};
use sqlx::PgPool;
use tower::ServiceExt;

async fn get_health(db: PgPool) -> (StatusCode, serde_json::Value) {
    let redis = connect_redis(&std::env::var("REDIS_URL").unwrap())
        .await
        .unwrap();
    let request = Request::get("/healthz").body(Body::empty()).unwrap();
    let response = router(AppState { db, redis })
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap())
}

#[sqlx::test]
async fn healthy_when_postgres_and_redis_answer(db: PgPool) {
    let (status, body) = get_health(db).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[sqlx::test]
async fn unavailable_when_postgres_is_gone(db: PgPool) {
    db.close().await;
    let (status, body) = get_health(db).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "unavailable");
    assert!(
        !body.to_string().contains("pool"),
        "leaks the cause: {body}"
    );
}
