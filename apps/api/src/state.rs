use std::sync::Arc;

use application::App;
use graphql::AppSchema;
use infrastructure::Db;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: Db,
    pub app: App,
    pub schema: AppSchema,
}
