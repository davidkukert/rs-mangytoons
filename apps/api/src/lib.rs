//! Manga platform API: configuration, HTTP server and bootstrap.

// the merged resolvers of the schema nest deeper than the default
#![recursion_limit = "256"]

pub mod config;
pub mod donations;
pub mod downloads;
pub mod graphql_http;
pub mod health;
pub mod http;
pub mod jobs;
pub mod metrics;
pub mod payments;
pub mod share;
pub mod state;
pub mod telemetry;

use std::{sync::Arc, time::Duration};

use anyhow::Context;
use infrastructure::{
    db::DbConfig,
    donations::{Donations, LivePix, NoDonations, PretendDonations},
    mailer::{FileMailer, Mailer, NoopMailer, SmtpMailer},
    payments::{MercadoPago, NoPayments, Payments, PretendPayments},
    push::{NoPush, PushSender, WebPush},
    sources::{PretendSources, PublicSources, WorkSources},
    storage::{ObjectStorage, S3Config, S3Storage},
    Db,
};

pub fn connect_db(config: &config::Config) -> anyhow::Result<Db> {
    infrastructure::db::connect(&DbConfig {
        url: config.database_url.clone(),
        max_connections: config.database_max_connections,
    })
    .context("invalid database configuration")
}

/// Builds the S3 storage adapter; creates the bucket when allowed.
pub async fn connect_storage(config: &config::Config) -> anyhow::Result<Arc<dyn ObjectStorage>> {
    let c = &config.storage;
    let storage = S3Storage::new(&S3Config {
        endpoint: c.endpoint.clone(),
        public_endpoint: c.public_endpoint.clone(),
        region: c.region.clone(),
        bucket: c.bucket.clone(),
        access_key: c.access_key.clone(),
        secret_key: c.secret_key.clone(),
    })
    .map_err(|e| anyhow::anyhow!(e))
    .context("invalid storage configuration")?;
    if c.auto_create_bucket {
        if let Err(e) = storage.ensure_bucket().await {
            tracing::warn!(error = %e, "could not ensure the storage bucket exists");
        }
    }
    Ok(Arc::new(storage))
}

/// Builds the shared application state around an existing pool, with the
/// mailer and storage selected by configuration.
pub async fn build_state(config: config::Config, db: Db) -> anyhow::Result<state::AppState> {
    let mailer: Arc<dyn Mailer> = match config.mailer {
        config::MailerKind::File => Arc::new(FileMailer::new(&config.mail_outbox_dir)),
        config::MailerKind::Disabled => Arc::new(NoopMailer),
        config::MailerKind::Smtp => {
            let settings = config.smtp.as_ref().context("SMTP settings missing")?;
            Arc::new(SmtpMailer::new(settings).map_err(anyhow::Error::msg)?)
        }
    };
    let push: Arc<dyn PushSender> = match &config.push {
        Some(p) => {
            Arc::new(WebPush::new(&p.private_key.0, &p.contact).map_err(anyhow::Error::msg)?)
        }
        None => Arc::new(NoPush),
    };
    let mut pretend = None;
    let payments: Arc<dyn Payments> = match &config.payments {
        config::PaymentsConfig::Disabled => Arc::new(NoPayments),
        config::PaymentsConfig::Pretend => {
            let p = Arc::new(PretendPayments::at(&config.api_public_url));
            pretend = Some(p.clone());
            p
        }
        config::PaymentsConfig::MercadoPago { token, secret } => {
            // they can't reach a development machine: the job asks instead
            let base = Some(config.api_public_url.trim_end_matches('/'));
            let notice = base
                .filter(|u| u.starts_with("https://"))
                .map(|u| format!("{u}/payments/notice"));
            Arc::new(MercadoPago::new(&token.0, &secret.0, notice).map_err(anyhow::Error::msg)?)
        }
    };
    let mut pretend_donations = None;
    let donations: Arc<dyn Donations> = match &config.donations {
        config::DonationsConfig::Disabled => Arc::new(NoDonations),
        config::DonationsConfig::Pretend => {
            let d = Arc::new(PretendDonations::at(&config.api_public_url));
            pretend_donations = Some(d.clone());
            d
        }
        config::DonationsConfig::LivePix {
            client_id,
            client_secret,
        } => {
            let done = format!(
                "{}/donations/done",
                config.api_public_url.trim_end_matches('/')
            );
            Arc::new(LivePix::new(client_id, &client_secret.0, done).map_err(anyhow::Error::msg)?)
        }
    };
    let money = application::Money {
        payments,
        donations,
    };
    let sources: Arc<dyn WorkSources> = if config.pretend_work_sources {
        Arc::new(PretendSources)
    } else {
        Arc::new(PublicSources::new().map_err(anyhow::Error::msg)?)
    };
    let storage = connect_storage(&config).await?;
    let mut state = build_state_with(config, db, mailer, push, money, sources, storage).await?;
    state.pretend = pretend;
    state.pretend_donations = pretend_donations;
    Ok(state)
}

/// Builds the state with explicit adapters (used by tests).
pub async fn build_state_with(
    config: config::Config,
    db: Db,
    mailer: Arc<dyn Mailer>,
    push: Arc<dyn PushSender>,
    money: application::Money,
    sources: Arc<dyn WorkSources>,
    storage: Arc<dyn ObjectStorage>,
) -> anyhow::Result<state::AppState> {
    let two_factor_key = config
        .two_factor_key
        .as_ref()
        .map(|k| infrastructure::two_factor::TwoFactorKey::new(&k.0).map(Arc::new))
        .transpose()
        .map_err(|e| anyhow::anyhow!("TWO_FACTOR_KEY: {e}"))?;
    let settings = application::Settings {
        access_token_ttl: Duration::from_secs(config.access_token_ttl_secs),
        refresh_token_ttl: Duration::from_secs(config.refresh_token_ttl_secs),
        password_reset_ttl: Duration::from_secs(config.password_reset_ttl_secs),
        reader_public_url: config.reader_public_url.clone(),
        media_url_ttl: Duration::from_secs(config.media_url_ttl_secs),
        media_max_file_bytes: config.media_max_file_bytes,
        upload_convert_time: Duration::from_secs(config.upload_convert_secs),
        two_factor_key,
        ..Default::default()
    };
    let app = application::App::new(db.clone(), settings, mailer, push, money, sources, storage);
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
        metrics: Arc::default(),
        pretend: None,
        pretend_donations: None,
    })
}

pub async fn serve(state: state::AppState) -> anyhow::Result<()> {
    let addr = state.config.bind_addr;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind {addr}"))?;
    tracing::info!(%addr, env = state.config.app_env.as_str(), "api listening");
    let (stop, stopped) = tokio::sync::watch::channel(());
    let publishing = tokio::spawn(jobs::publish_scheduled(state.clone(), stopped.clone()));
    let cleaning = tokio::spawn(jobs::clean_notifications(state.clone(), stopped.clone()));
    let delivering = tokio::spawn(jobs::deliver_notices(state.clone(), stopped.clone()));
    let billing = tokio::spawn(jobs::keep_billing(state.clone(), stopped.clone()));
    let copying = tokio::spawn(jobs::make_page_copies(state.clone(), stopped.clone()));
    let collecting = tokio::spawn(jobs::collect_media(state.clone(), stopped));
    axum::serve(
        listener,
        http::router(state).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    // let a run in progress finish before exiting
    drop(stop);
    let _ = tokio::join!(publishing, cleaning, delivering, billing, copying, collecting);
    Ok(())
}

/// Ctrl+C, or SIGTERM as sent by `docker stop`.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            },
            Err(e) => {
                tracing::warn!(error = %e, "cannot listen for SIGTERM");
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutdown signal received");
}
