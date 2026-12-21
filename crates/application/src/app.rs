use std::sync::Arc;

use infrastructure::Db;

/// Tunables used by use cases.
#[derive(Debug, Clone)]
pub struct Settings {
    pub version: &'static str,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
        }
    }
}

/// Entry point to every use case. Cheap to clone.
#[derive(Clone)]
pub struct App {
    pub db: Db,
    pub settings: Arc<Settings>,
}

impl App {
    pub fn new(db: Db, settings: Settings) -> Self {
        Self {
            db,
            settings: Arc::new(settings),
        }
    }
}
