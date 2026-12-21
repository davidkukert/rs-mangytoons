use crate::App;

pub struct SystemHealth {
    pub version: &'static str,
    pub database: bool,
}

impl App {
    pub async fn health(&self) -> SystemHealth {
        SystemHealth {
            version: self.settings.version,
            database: infrastructure::db::ping(&self.db).await,
        }
    }
}
