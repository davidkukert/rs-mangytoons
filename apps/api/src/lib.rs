//! Manga platform API: configuration, HTTP server and bootstrap.

pub mod config;
pub mod health;
pub mod http;
pub mod state;
pub mod telemetry;

use std::sync::Arc;

use anyhow::Context;

pub async fn build_state(config: config::Config) -> anyhow::Result<state::AppState> {
    Ok(state::AppState {
        config: Arc::new(config),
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
