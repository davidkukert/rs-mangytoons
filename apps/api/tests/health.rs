use axum::{body::Body, http::Request};
use tower::ServiceExt;

#[tokio::test]
async fn health_endpoint_returns_ok() {
    let config = api::config::Config::from_source(&[("APP_ENV", "development")]).unwrap();
    let state = api::build_state(config).await.unwrap();
    let app = api::http::router(state);

    let res = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    assert!(res.headers().contains_key("x-request-id"));
    let body = axum::body::to_bytes(res.into_body(), 1024).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "ok");
}
