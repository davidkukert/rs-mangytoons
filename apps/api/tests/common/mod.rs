//! Shared helpers for HTTP-level integration tests.
#![allow(dead_code)]

use axum::{
    body::Body,
    http::{header, Request},
    Router,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

pub struct TestApp {
    pub router: Router,
    pub pool: PgPool,
}

pub fn test_config() -> api::config::Config {
    api::config::Config::from_source(&[
        ("APP_ENV", "development"),
        ("DATABASE_URL", "postgres://unused@localhost/unused"),
        ("CORS_ALLOWED_ORIGINS", "http://localhost:3000"),
    ])
    .unwrap()
}

impl TestApp {
    pub async fn new(pool: PgPool) -> Self {
        let state = api::build_state(test_config(), pool.clone()).await.unwrap();
        Self {
            router: api::http::router(state),
            pool,
        }
    }

    /// Same as `new`, with the development catalog seed applied.
    pub async fn seeded(pool: PgPool) -> Self {
        infrastructure::seed::seed_catalog(&pool).await.unwrap();
        Self::new(pool).await
    }

    pub async fn gql(&self, query: &str, variables: Value) -> Value {
        self.gql_with(query, variables, None).await
    }

    pub async fn gql_with(&self, query: &str, variables: Value, token: Option<&str>) -> Value {
        let mut req = Request::post("/graphql").header(header::CONTENT_TYPE, "application/json");
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let body = json!({ "query": query, "variables": variables }).to_string();
        let res = self
            .router
            .clone()
            .oneshot(req.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(res.into_body(), 10 * 1024 * 1024)
            .await
            .unwrap();
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| panic!("non-JSON response: {}", String::from_utf8_lossy(&bytes)))
    }
}

/// First error code of a GraphQL response (panics if there is none).
pub fn error_code(res: &Value) -> String {
    res["errors"][0]["extensions"]["code"]
        .as_str()
        .unwrap_or_else(|| panic!("expected an error, got {res}"))
        .to_string()
}

/// Asserts that the response has no errors and returns `data`.
pub fn data(res: Value) -> Value {
    assert!(
        res.get("errors").is_none(),
        "unexpected errors: {}",
        res["errors"]
    );
    res["data"].clone()
}
