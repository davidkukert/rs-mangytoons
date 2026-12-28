use std::{sync::Arc, time::Duration};

use infrastructure::{
    donations::Donations,
    mailer::Mailer,
    payments::Payments,
    push::PushSender,
    sources::{SourceCover, WorkSources},
    storage::ObjectStorage,
    two_factor::TwoFactorKey,
    Db,
};

use domain::{
    catalog::{TaxonomyKind, Term},
    source::{SourceHit, SourceWork, WorkSource},
};

use crate::{cache::TtlCache, rate_limit::RateLimiter};

/// Tunables used by use cases.
#[derive(Debug, Clone)]
pub struct Settings {
    pub version: &'static str,
    pub access_token_ttl: Duration,
    pub refresh_token_ttl: Duration,
    pub password_reset_ttl: Duration,
    /// Base URL of the reader app, used in e-mail links.
    pub reader_public_url: String,
    /// Minimum validity of signed media URLs.
    pub media_url_ttl: Duration,
    /// Maximum accepted size of one uploaded image.
    pub media_max_file_bytes: usize,
    /// Past this, an upload stops converting its images and is refused.
    pub upload_convert_time: Duration,
    /// Without it, nobody can turn on the sign-in in two steps.
    pub two_factor_key: Option<Arc<TwoFactorKey>>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            access_token_ttl: Duration::from_secs(15 * 60),
            refresh_token_ttl: Duration::from_secs(30 * 24 * 3600),
            password_reset_ttl: Duration::from_secs(3600),
            reader_public_url: "http://localhost:3000".into(),
            media_url_ttl: Duration::from_secs(3600),
            media_max_file_bytes: 20 * 1024 * 1024,
            upload_convert_time: Duration::from_secs(60),
            two_factor_key: None,
        }
    }
}

/// Entry point to every use case. Cheap to clone.
#[derive(Clone)]
pub struct App {
    pub db: Db,
    pub settings: Arc<Settings>,
    pub mailer: Arc<dyn Mailer>,
    pub push: Arc<dyn PushSender>,
    pub payments: Arc<dyn Payments>,
    pub donations: Arc<dyn Donations>,
    pub rate_limiter: Arc<RateLimiter>,
    pub storage: Arc<dyn ObjectStorage>,
    /// Live (non-deleted) genres, categories and tags; see [`crate::cache`].
    pub term_cache: Arc<TtlCache<TaxonomyKind, Vec<Term>>>,
    /// Public catalogs, and their last answers: they ask not to repeat questions.
    pub sources: Arc<dyn WorkSources>,
    pub source_searches: Arc<TtlCache<(WorkSource, String), Vec<SourceHit>>>,
    pub source_works: Arc<TtlCache<(WorkSource, String), SourceWork>>,
    pub source_thumbs: Arc<TtlCache<String, Option<SourceCover>>>,
}

/// Who takes what is bought and what is given.
pub struct Money {
    pub payments: Arc<dyn Payments>,
    pub donations: Arc<dyn Donations>,
}

impl App {
    pub fn new(
        db: Db,
        settings: Settings,
        mailer: Arc<dyn Mailer>,
        push: Arc<dyn PushSender>,
        money: Money,
        sources: Arc<dyn WorkSources>,
        storage: Arc<dyn ObjectStorage>,
    ) -> Self {
        Self {
            db,
            settings: Arc::new(settings),
            mailer,
            push,
            payments: money.payments,
            donations: money.donations,
            rate_limiter: Arc::new(RateLimiter::default()),
            storage,
            term_cache: Arc::new(TtlCache::new(Duration::from_secs(300))),
            sources,
            source_searches: Arc::new(TtlCache::new(Duration::from_secs(600))),
            source_works: Arc::new(TtlCache::new(Duration::from_secs(3600))),
            source_thumbs: Arc::new(TtlCache::new(Duration::from_secs(600))),
        }
    }
}
