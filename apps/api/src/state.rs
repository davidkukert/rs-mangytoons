use std::sync::Arc;

use application::App;
use graphql::AppSchema;
use infrastructure::Db;

use crate::{config::Config, metrics::Metrics};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: Db,
    pub app: App,
    pub schema: AppSchema,
    pub metrics: Arc<Metrics>,
    /// The pretended page to pay; never in production.
    pub pretend: Option<Arc<infrastructure::payments::PretendPayments>>,
    /// The same for donations.
    pub pretend_donations: Option<Arc<infrastructure::donations::PretendDonations>>,
}
