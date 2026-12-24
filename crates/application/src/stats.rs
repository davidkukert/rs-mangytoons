//! What is read on the site, in sums by day (`stats.view`).

use std::collections::HashMap;

use domain::Permission;
use infrastructure::repos::{
    self,
    stats::{ChapterReading, ReadingDay, SubscriptionDay, WorkReading},
};
use uuid::Uuid;

use crate::{
    auth::ip_key, rate_limit::policy, ratings::IDLE_DAYS, Actor, App, AppError, AppResult,
};

pub const MAX_DAYS: i32 = 366;
const MAX_ROWS: i64 = 100;

pub struct Stats {
    pub days: Vec<ReadingDay>,
    /// Empty for one work.
    pub works: Vec<WorkReading>,
    pub chapters: Vec<ChapterReading>,
    /// By day; `None` for one work.
    pub accounts: Option<HashMap<chrono::NaiveDate, i64>>,
    /// Also `None` without `billing.manage`.
    pub subscriptions: Option<HashMap<chrono::NaiveDate, SubscriptionDay>>,
}

impl App {
    pub async fn site_stats(
        &self,
        actor: &Actor,
        days: i32,
        work: Option<Uuid>,
    ) -> AppResult<Stats> {
        actor.require(Permission::StatsView)?;
        let days = days.clamp(1, MAX_DAYS);
        let (by_day, mut chapters) = tokio::try_join!(
            repos::stats::days(&self.db, days, work, None),
            repos::stats::chapters(
                &self.db,
                days,
                work,
                None,
                if work.is_some() { 5000 } else { MAX_ROWS }
            ),
        )?;
        if let Some(work) = work {
            let stopped: HashMap<Uuid, i64> =
                repos::ratings::chapter_readers(&self.db, work, IDLE_DAYS)
                    .await?
                    .into_iter()
                    .map(|c| (c.id, c.stopped))
                    .collect();
            for c in &mut chapters {
                c.stopped = Some(stopped.get(&c.id).copied().unwrap_or(0));
            }
            return Ok(Stats {
                days: by_day,
                works: Vec::new(),
                chapters,
                accounts: None,
                subscriptions: None,
            });
        }
        let (works, accounts) = tokio::try_join!(
            repos::stats::works(&self.db, days, MAX_ROWS),
            repos::stats::new_accounts(&self.db, days),
        )?;
        let subscriptions = if actor.has(Permission::BillingManage) {
            let rows = repos::stats::subscriptions(&self.db, days).await?;
            Some(rows.into_iter().map(|r| (r.day, r)).collect())
        } else {
            None
        };
        Ok(Stats {
            days: by_day,
            works,
            chapters,
            accounts: Some(accounts.into_iter().collect()),
            subscriptions,
        })
    }

    /// A visitor opened or finished a chapter. Who is signed in is counted
    /// with the reading progress. Too many from one address stop counting,
    /// without an error.
    pub async fn count_visitor_reading(
        &self,
        actor: &Actor,
        chapter: Uuid,
        finished: bool,
    ) -> AppResult<()> {
        if actor.is_authenticated() {
            return Ok(());
        }
        let key = format!("reading:{finished}:{}", ip_key(actor));
        if self.rate_limiter.hit(&key, policy::READINGS_PER_IP).is_ok() {
            repos::stats::count_reading(&self.db, chapter, true, !finished, finished)
                .await
                .map_err(AppError::from)?;
        }
        Ok(())
    }
}
