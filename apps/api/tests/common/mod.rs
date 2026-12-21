//! Shared helpers for HTTP-level integration tests.
#![allow(dead_code)]

use axum::{
    body::Body,
    http::{header, Request},
    Router,
};
use infrastructure::mailer::MemoryMailer;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;

pub struct TestApp {
    pub router: Router,
    pub pool: PgPool,
    pub mailer: Arc<MemoryMailer>,
}

pub const PASSWORD: &str = "test-password-123";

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
        let mailer = Arc::new(MemoryMailer::default());
        let state = api::build_state_with_mailer(test_config(), pool.clone(), mailer.clone())
            .await
            .unwrap();
        Self {
            router: api::http::router(state),
            pool,
            mailer,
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

/// Tokens of a signed-in test user.
#[derive(Debug, Clone)]
pub struct Session {
    pub user_id: String,
    pub access: String,
    pub refresh: String,
}

const AUTH_FIELDS: &str = "accessToken refreshToken user { id }";

impl TestApp {
    /// Registers a reader account and returns its session.
    pub async fn register(&self, username: &str) -> Session {
        let q = format!(
            "mutation($i: RegisterInputGql!) {{ register(input: $i) {{ {AUTH_FIELDS} }} }}"
        );
        let res = self
            .gql(
                &q,
                json!({ "i": { "email": format!("{username}@example.com"), "username": username, "password": PASSWORD } }),
            )
            .await;
        session_from(&data(res)["register"])
    }

    pub async fn login(&self, login: &str, password: &str) -> Value {
        let q = format!("mutation($l: String!, $p: String!) {{ login(input: {{ login: $l, password: $p }}) {{ {AUTH_FIELDS} }} }}");
        self.gql(&q, json!({ "l": login, "p": password })).await
    }

    /// Registers a user and grants a role directly in the database.
    pub async fn user_with_role(&self, username: &str, role: &str) -> Session {
        let s = self.register(username).await;
        sqlx::query("INSERT INTO user_roles (user_id, role_id) SELECT $1::uuid, id FROM roles WHERE key = $2")
            .bind(&s.user_id)
            .bind(role)
            .execute(&self.pool)
            .await
            .unwrap();
        s
    }

    pub async fn as_user(&self, s: &Session, query: &str, variables: Value) -> Value {
        self.gql_with(query, variables, Some(&s.access)).await
    }
}

pub fn session_from(v: &Value) -> Session {
    Session {
        user_id: v["user"]["id"].as_str().unwrap().to_string(),
        access: v["accessToken"].as_str().unwrap().to_string(),
        refresh: v["refreshToken"].as_str().unwrap().to_string(),
    }
}
