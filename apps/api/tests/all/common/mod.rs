//! Shared helpers for HTTP-level integration tests.
#![allow(dead_code)]

use axum::{
    body::Body,
    http::{header, Request},
    Router,
};
use infrastructure::{
    chain::{ChainPayments, PretendChain},
    mailer::MemoryMailer,
    payments::{Payments, PretendPayments},
    push::MemoryPush,
    sources::PretendSources,
    storage::MemoryStorage,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;

pub struct TestApp {
    pub router: Router,
    pub pool: PgPool,
    pub mailer: Arc<MemoryMailer>,
    pub push: Arc<MemoryPush>,
    pub payments: Arc<PretendPayments>,
    /// Instead of the ones above, in [`TestApp::with_chain`].
    pub chain: Arc<ChainPayments<PretendChain>>,
    pub storage: Arc<MemoryStorage>,
    /// Use cases, for maintenance commands (`media-gc`, `media-variants`).
    pub app: application::App,
}

pub const PASSWORD: &str = "test-password-123";

pub fn test_config() -> api::config::Config {
    test_config_with(&[])
}

/// Test configuration with extra/overridden variables.
pub fn test_config_with(extra: &[(&str, &str)]) -> api::config::Config {
    let mut vars = vec![
        ("APP_ENV", "development"),
        ("DATABASE_URL", "postgres://unused@localhost/unused"),
        ("CORS_ALLOWED_ORIGINS", "http://localhost:3000"),
        ("S3_ENDPOINT", "http://127.0.0.1:1"),
        ("S3_BUCKET", "test-media"),
        ("S3_ACCESS_KEY", "test"),
        ("S3_SECRET_KEY", "test-secret"),
        (
            "TWO_FACTOR_KEY",
            "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8",
        ),
        ("MEDIA_MAX_FILE_BYTES", "200000"),
        ("MAX_UPLOAD_REQUEST_BYTES", "2000000"),
    ];
    for (k, v) in extra {
        vars.retain(|(name, _)| name != k);
        vars.push((k, v));
    }
    api::config::Config::from_source(&vars).unwrap()
}

impl TestApp {
    pub async fn new(pool: PgPool) -> Self {
        Self::with_config(pool, test_config()).await
    }

    pub async fn with_config(pool: PgPool, config: api::config::Config) -> Self {
        Self::build(pool, config, false).await
    }

    /// Sells in coins of a (pretended) network.
    pub async fn with_chain(pool: PgPool) -> Self {
        infrastructure::seed::seed_catalog(&pool).await.unwrap();
        Self::build(pool, test_config(), true).await
    }

    async fn build(pool: PgPool, config: api::config::Config, chain: bool) -> Self {
        let mailer = Arc::new(MemoryMailer::default());
        let push = Arc::new(MemoryPush::default());
        let payments = Arc::new(PretendPayments::default());
        let storage = Arc::new(MemoryStorage::default());
        let network = Arc::new(ChainPayments::new(
            PretendChain::default(),
            "http://localhost:3000",
        ));
        let provider: Arc<dyn Payments> = match chain {
            true => network.clone(),
            false => payments.clone(),
        };
        let state = api::build_state_with(
            config,
            pool.clone(),
            mailer.clone(),
            push.clone(),
            provider,
            Arc::new(PretendSources),
            storage.clone(),
        )
        .await
        .unwrap();
        Self {
            app: state.app.clone(),
            router: api::http::router(state),
            pool,
            mailer,
            push,
            payments,
            chain: network,
            storage,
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

    /// GraphQL multipart request (spec: operations + map + files). Each file
    /// is `(variable path, file name, bytes)`, e.g. `("variables.files.0", ..)`.
    /// Returns the HTTP status and the parsed body.
    pub async fn upload(
        &self,
        token: Option<&str>,
        query: &str,
        variables: Value,
        files: Vec<(String, String, Vec<u8>)>,
    ) -> (u16, Value) {
        let boundary = "----mangytoons-test-boundary";
        let mut body: Vec<u8> = Vec::new();
        let mut part = |name: &str, filename: Option<&str>, content: &[u8]| {
            body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
            match filename {
                Some(f) => body.extend_from_slice(
                    format!("Content-Disposition: form-data; name=\"{name}\"; filename=\"{f}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes(),
                ),
                None => body.extend_from_slice(
                    format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
                ),
            }
            body.extend_from_slice(content);
            body.extend_from_slice(b"\r\n");
        };
        let operations = json!({ "query": query, "variables": variables }).to_string();
        part("operations", None, operations.as_bytes());
        let map: serde_json::Map<String, Value> = files
            .iter()
            .enumerate()
            .map(|(i, (path, _, _))| (i.to_string(), json!([path])))
            .collect();
        part("map", None, Value::Object(map).to_string().as_bytes());
        for (i, (_, name, bytes)) in files.iter().enumerate() {
            part(&i.to_string(), Some(name), bytes);
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

        let mut req = Request::post("/graphql").header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        );
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let res = self
            .router
            .clone()
            .oneshot(req.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let status = res.status().as_u16();
        let bytes = axum::body::to_bytes(res.into_body(), 10 * 1024 * 1024)
            .await
            .unwrap();
        let value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| panic!("non-JSON response: {}", String::from_utf8_lossy(&bytes)));
        (status, value)
    }
}

/// A valid PNG of the given size.
pub fn png(width: u32, height: u32) -> Vec<u8> {
    infrastructure::images::encode_png(width, height, |x, y| [(x % 256) as u8, (y % 256) as u8, 90])
}

pub fn session_from(v: &Value) -> Session {
    Session {
        user_id: v["user"]["id"].as_str().unwrap().to_string(),
        access: v["accessToken"].as_str().unwrap().to_string(),
        refresh: v["refreshToken"].as_str().unwrap().to_string(),
    }
}
