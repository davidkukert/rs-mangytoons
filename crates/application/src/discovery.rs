//! What to read next: the calendar of new chapters and suggestions.

use domain::{catalog::Work, Timestamp};
use infrastructure::repos;
use uuid::Uuid;

use crate::{Actor, App, AppResult};

#[derive(Debug, Clone)]
pub struct ScheduledChapter {
    pub work: Work,
    pub number: f64,
    pub scheduled_at: Timestamp,
    pub free_at: Option<Timestamp>,
    pub paid: bool,
}

pub struct Recommendation {
    pub work: Work,
    /// What the person has that is most like it.
    pub because: Work,
    /// They read it; otherwise it is only in the library or a favorite.
    pub was_read: bool,
}

impl App {
    /// The most days the calendar covers.
    pub const CALENDAR_DAYS: i32 = 31;

    pub async fn release_calendar(&self, days: i32) -> AppResult<Vec<ScheduledChapter>> {
        let days = days.clamp(1, Self::CALENDAR_DAYS);
        let list = repos::calendar::upcoming(&self.db, days, 300).await?;
        self.with_works(list).await
    }

    pub async fn next_releases(&self, works: &[Uuid]) -> AppResult<Vec<ScheduledChapter>> {
        let list = repos::calendar::next(&self.db, works).await?;
        self.with_works(list).await
    }

    async fn with_works(
        &self,
        list: Vec<repos::calendar::Release>,
    ) -> AppResult<Vec<ScheduledChapter>> {
        let mut ids: Vec<Uuid> = list.iter().map(|r| r.work_id).collect();
        ids.sort_unstable();
        ids.dedup();
        let works = repos::works::find_many(&self.db, &ids).await?;
        Ok(list
            .into_iter()
            .filter_map(|r| {
                Some(ScheduledChapter {
                    work: works.iter().find(|w| w.id == r.work_id)?.clone(),
                    number: r.number,
                    scheduled_at: r.scheduled_at,
                    free_at: r.free_at,
                    paid: r.paid,
                })
            })
            .collect())
    }

    /// Works like the ones the person has, each with the reason. Empty for
    /// visitors, for who turned it off and while there is nothing to go by.
    pub async fn recommendations(
        &self,
        actor: &Actor,
        limit: i32,
    ) -> AppResult<Vec<Recommendation>> {
        let Some(user) = actor.user_id else {
            return Ok(Vec::new());
        };
        let list =
            repos::library::recommendations(&self.db, user, limit.clamp(1, 50) as i64).await?;
        let ids: Vec<Uuid> = list.iter().flat_map(|r| [r.work_id, r.because]).collect();
        let works = repos::works::find_many(&self.db, &ids).await?;
        let get = |id| works.iter().find(|w| w.id == id).cloned();
        Ok(list
            .into_iter()
            .filter_map(|r| {
                Some(Recommendation {
                    work: get(r.work_id)?,
                    because: get(r.because)?,
                    was_read: r.was_read,
                })
            })
            .collect())
    }

    pub async fn set_recommendations(&self, actor: &Actor, enabled: bool) -> AppResult<()> {
        let user = actor.require_user()?;
        repos::users::set_recommendations(&self.db, user, enabled).await?;
        Ok(())
    }
}
