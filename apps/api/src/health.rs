//! Liveness and readiness endpoints.

use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use serde::Serialize;

use crate::state::AppState;

#[derive(Serialize)]
pub struct HealthBody {
    pub status: &'static str,
    pub version: &'static str,
    pub environment: &'static str,
}

/// Liveness: the process is up and able to serve HTTP.
pub async fn health(State(state): State<AppState>) -> Json<HealthBody> {
    Json(HealthBody {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        environment: state.config.app_env.as_str(),
    })
}

#[derive(Serialize)]
pub struct ReadyBody {
    pub status: &'static str,
    pub checks: Vec<Check>,
}

#[derive(Serialize)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
}

/// Readiness: dependencies required to serve traffic are reachable.
pub async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    let (database, storage) = tokio::join!(
        infrastructure::db::ping(&state.db),
        state.app.storage.is_healthy()
    );
    let checks = vec![
        Check {
            name: "database",
            ok: database,
        },
        Check {
            name: "storage",
            ok: storage,
        },
    ];
    let ok = checks.iter().all(|c| c.ok);
    let code = if ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        code,
        Json(ReadyBody {
            status: if ok { "ready" } else { "unavailable" },
            checks,
        }),
    )
}
