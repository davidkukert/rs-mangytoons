//! Manga platform API: configuration, HTTP server and bootstrap.

pub mod config;
pub mod graphql_http;
pub mod health;
pub mod http;
pub mod state;
pub mod telemetry;

use std::sync::Arc;

use anyhow::Context;
use infrastructure::{db::DbConfig, Db};

pub fn connect_db(config: &config::Config) -> anyhow::Result<Db> {
    infrastructure::db::connect(&DbConfig {
        url: config.database_url.clone(),
        max_connections: config.database_max_connections,
    })
    .context("invalid database configuration")
}

/// Builds the shared application state around an existing pool.
pub async fn build_state(config: config::Config, db: Db) -> anyhow::Result<state::AppState> {
    let app = application::App::new(db.clone(), application::Settings::default());
    let schema = graphql::build_schema(
        app.clone(),
        &graphql::SchemaOptions {
            introspection: config.graphql_introspection,
            ..Default::default()
        },
    );
    Ok(state::AppState {
        config: Arc::new(config),
        db,
        app,
        schema,
    })
}

pub async fn serve(state: state::AppState) -> anyhow::Result<()> {
    let addr = state.config.bind_addr;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind {addr}"))?;
    tracing::info!(%addr, env = state.config.app_env.as_str(), "api listening");
    axum::serve(
        listener,
        http::router(state).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutdown signal received");
}
