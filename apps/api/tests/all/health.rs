use axum::{body::Body, http::Request};
use sqlx::PgPool;
use tower::ServiceExt;

use std::sync::Arc;

use infrastructure::{mailer::NoopMailer, storage::MemoryStorage};

async fn app(pool: PgPool) -> axum::Router {
    let config = api::config::Config::from_source(&[
        ("APP_ENV", "development"),
        ("DATABASE_URL", "postgres://unused@localhost/unused"),
        ("S3_ENDPOINT", "http://127.0.0.1:1"),
        ("S3_BUCKET", "test-media"),
        ("S3_ACCESS_KEY", "test"),
        ("S3_SECRET_KEY", "test-secret"),
    ])
    .unwrap();
    let state = api::build_state_with(
        config,
        pool,
        Arc::new(NoopMailer),
        Arc::new(infrastructure::push::NoPush),
        application::Money {
            payments: Arc::new(infrastructure::payments::NoPayments),
            donations: Arc::new(infrastructure::donations::NoDonations),
        },
        Arc::new(infrastructure::sources::PretendSources),
        Arc::new(MemoryStorage::default()),
    )
    .await
    .unwrap();
    api::http::router(state)
}

async fn get_json(app: axum::Router, path: &str) -> (u16, serde_json::Value) {
    let res = app
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status().as_u16();
    assert!(res.headers().contains_key("x-request-id"));
    let body = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn health_endpoint_returns_ok(pool: PgPool) {
    let (status, json) = get_json(app(pool).await, "/health").await;
    assert_eq!(status, 200);
    assert_eq!(json["status"], "ok");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn ready_endpoint_checks_database(pool: PgPool) {
    let (status, json) = get_json(app(pool.clone()).await, "/ready").await;
    assert_eq!(status, 200);
    assert_eq!(json["checks"][0]["name"], "database");
    assert_eq!(json["checks"][0]["ok"], true);
    assert_eq!(json["checks"][1]["name"], "storage");

    pool.close().await;
    let (status, json) = get_json(app(pool).await, "/ready").await;
    assert_eq!(status, 503);
    assert_eq!(json["status"], "unavailable");
}
