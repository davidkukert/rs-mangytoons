use std::{sync::Arc, time::Duration};

use infrastructure::{mailer::Mailer, Db};

use crate::rate_limit::RateLimiter;

/// Tunables used by use cases.
#[derive(Debug, Clone)]
pub struct Settings {
    pub version: &'static str,
    pub access_token_ttl: Duration,
    pub refresh_token_ttl: Duration,
    pub password_reset_ttl: Duration,
    /// Base URL of the reader app, used in e-mail links.
    pub reader_public_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            access_token_ttl: Duration::from_secs(15 * 60),
            refresh_token_ttl: Duration::from_secs(30 * 24 * 3600),
            password_reset_ttl: Duration::from_secs(3600),
            reader_public_url: "http://localhost:3000".into(),
        }
    }
}

/// Entry point to every use case. Cheap to clone.
#[derive(Clone)]
pub struct App {
    pub db: Db,
    pub settings: Arc<Settings>,
    pub mailer: Arc<dyn Mailer>,
    pub rate_limiter: Arc<RateLimiter>,
}

impl App {
    pub fn new(db: Db, settings: Settings, mailer: Arc<dyn Mailer>) -> Self {
        Self {
            db,
            settings: Arc::new(settings),
            mailer,
            rate_limiter: Arc::new(RateLimiter::default()),
        }
    }
}
