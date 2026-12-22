//! Ratings of works by readers, and how a work is doing (for the panel).

use domain::{catalog::Work, rating, Permission};
use infrastructure::repos::{
    self,
    ratings::{ChapterReaders, WorkTotals},
};
use uuid::Uuid;

use crate::{Actor, App, AppError, AppResult};

/// Days without reading after which a reader counts as having stopped.
pub const IDLE_DAYS: i32 = 14;

pub struct WorkInsights {
    pub work: Work,
    pub totals: WorkTotals,
    /// Ratings of each score, from 1 to 10.
    pub distribution: Vec<i64>,
    pub chapters: Vec<ChapterReaders>,
}

impl App {
    /// Rates a work, or changes the rating. New ratings are only for who
    /// finished a chapter of it.
    pub async fn rate_work(&self, actor: &Actor, work_id: Uuid, score: i32) -> AppResult<Work> {
        let user = actor.require_user()?;
        let score = rating::validate_score(score)?;
        self.readable_work(actor, work_id).await?;
        let rated = repos::ratings::states_for(&self.db, user, &[work_id])
            .await?
            .iter()
            .any(|(_, score, finished)| score.is_some() || *finished);
        if !rated {
            return Err(AppError::Conflict(
                "finish a chapter before rating the work".into(),
            ));
        }
        repos::ratings::upsert(&self.db, user, work_id, score).await?;
        self.readable_work(actor, work_id).await
    }

    /// Idempotent.
    pub async fn remove_rating(&self, actor: &Actor, work_id: Uuid) -> AppResult<Work> {
        let user = actor.require_user()?;
        repos::ratings::remove(&self.db, user, work_id).await?;
        self.readable_work(actor, work_id).await
    }

    pub async fn work_insights(&self, actor: &Actor, work_id: Uuid) -> AppResult<WorkInsights> {
        actor.require(Permission::DashboardRead)?;
        let work = repos::works::find_by_id(&self.db, work_id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        let (totals, distribution, chapters) = tokio::try_join!(
            repos::ratings::work_totals(&self.db, work_id),
            repos::ratings::distribution(&self.db, work_id),
            repos::ratings::chapter_readers(&self.db, work_id, IDLE_DAYS),
        )?;
        Ok(WorkInsights {
            work,
            totals,
            distribution,
            chapters,
        })
    }
}
