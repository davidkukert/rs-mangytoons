//! Administration dashboard indicators (`dashboard.read`).

use domain::Permission;
use infrastructure::repos::{
    self,
    dashboard::{DailyActivity, TopWork, Totals},
};

use crate::{Actor, App, AppResult};

pub struct Dashboard {
    pub totals: Totals,
    pub activity: Vec<DailyActivity>,
    pub top_works: Vec<TopWork>,
}

impl App {
    pub async fn dashboard(&self, actor: &Actor, days: i32) -> AppResult<Dashboard> {
        actor.require(Permission::DashboardRead)?;
        let days = days.clamp(1, 90);
        Ok(Dashboard {
            totals: repos::dashboard::totals(&self.db).await?,
            activity: repos::dashboard::daily_activity(&self.db, days).await?,
            top_works: repos::dashboard::top_works(&self.db, 10).await?,
        })
    }
}
