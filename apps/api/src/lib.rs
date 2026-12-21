//! Manga platform API: configuration, HTTP server and bootstrap.

pub mod config;
pub mod graphql_http;
pub mod health;
pub mod http;
pub mod state;
pub mod telemetry;

use std::{sync::Arc, time::Duration};

use anyhow::Context;
use infrastructure::{
    db::DbConfig,
    mailer::{FileMailer, Mailer, NoopMailer},
    Db,
};

pub fn connect_db(config: &config::Config) -> anyhow::Result<Db> {
    infrastructure::db::connect(&DbConfig {
        url: config.database_url.clone(),
        max_connections: config.database_max_connections,
    })
    .context("invalid database configuration")
}

/// Builds the shared application state around an existing pool, with the
/// mailer selected by configuration.
pub async fn build_state(config: config::Config, db: Db) -> anyhow::Result<state::AppState> {
    let mailer: Arc<dyn Mailer> = match config.mailer {
        config::MailerKind::File => Arc::new(FileMailer::new(&config.mail_outbox_dir)),
        config::MailerKind::Disabled => Arc::new(NoopMailer),
    };
    build_state_with_mailer(config, db, mailer).await
}

pub async fn build_state_with_mailer(
    config: config::Config,
    db: Db,
    mailer: Arc<dyn Mailer>,
) -> anyhow::Result<state::AppState> {
    let settings = application::Settings {
        access_token_ttl: Duration::from_secs(config.access_token_ttl_secs),
        refresh_token_ttl: Duration::from_secs(config.refresh_token_ttl_secs),
        password_reset_ttl: Duration::from_secs(config.password_reset_ttl_secs),
        reader_public_url: config.reader_public_url.clone(),
        ..Default::default()
    };
    let app = application::App::new(db.clone(), settings, mailer);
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
