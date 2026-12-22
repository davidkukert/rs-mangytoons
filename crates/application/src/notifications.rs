//! Notices in the bell and what each person wants to hear about, and where.
//! Push and e-mail are in `deliveries`.

use chrono::{Duration, Utc};
use domain::notification::{Notification, NotificationChannel, NotificationTopic};
use infrastructure::repos;
use uuid::Uuid;

use crate::{
    pagination::{encode_cursor, Page, PageRequest, TimeCursor, MAX_PAGE_SIZE},
    Actor, App, AppError, AppResult,
};

/// Older notices are deleted by the periodic job.
const KEEP_DAYS: i64 = 90;

impl App {
    pub async fn my_notifications(
        &self,
        actor: &Actor,
        page: PageRequest,
    ) -> AppResult<Page<Notification>> {
        let user = actor.require_user()?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let rows = repos::notifications::list(&self.db, user, after, size + 1).await?;
        let total = repos::notifications::count(&self.db, user, false).await?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |n| encode_cursor(&TimeCursor(n.created_at, n.id)),
            |n| n,
        ))
    }

    pub async fn unread_notification_count(&self, actor: &Actor) -> AppResult<i64> {
        let user = actor.require_user()?;
        Ok(repos::notifications::count(&self.db, user, true).await?)
    }

    /// Returns how many changed. Ids of other accounts are ignored.
    pub async fn mark_notifications_read(&self, actor: &Actor, ids: &[Uuid]) -> AppResult<u64> {
        let user = actor.require_user()?;
        if ids.len() > MAX_PAGE_SIZE as usize {
            return Err(AppError::validation(
                "ids",
                &format!("must have at most {MAX_PAGE_SIZE} items"),
            ));
        }
        Ok(repos::notifications::mark_read(&self.db, user, Some(ids)).await?)
    }

    pub async fn mark_all_notifications_read(&self, actor: &Actor) -> AppResult<u64> {
        let user = actor.require_user()?;
        Ok(repos::notifications::mark_read(&self.db, user, None).await?)
    }

    /// Idempotent. Notices already received stay.
    pub async fn set_work_muted(
        &self,
        actor: &Actor,
        work_id: Uuid,
        muted: bool,
    ) -> AppResult<bool> {
        let user = actor.require_user()?;
        if muted {
            self.readable_work(actor, work_id).await?;
        }
        repos::notifications::set_muted(&self.db, user, work_id, muted).await?;
        Ok(muted)
    }

    /// Every topic and channel, with the default where nothing was chosen.
    pub async fn notification_preferences(
        &self,
        actor: &Actor,
    ) -> AppResult<Vec<(NotificationTopic, NotificationChannel, bool)>> {
        let user = actor.require_user()?;
        let chosen = repos::notifications::preferences(&self.db, user).await?;
        let mut out = Vec::new();
        for topic in NotificationTopic::ALL {
            for channel in NotificationChannel::ALL {
                let enabled = chosen
                    .iter()
                    .find(|c| c.0 == *topic && c.1 == *channel)
                    .map_or(channel.default_enabled(), |c| c.2);
                out.push((*topic, *channel, enabled));
            }
        }
        Ok(out)
    }

    /// Notices already received stay.
    pub async fn set_notification_preference(
        &self,
        actor: &Actor,
        topic: NotificationTopic,
        channel: NotificationChannel,
        enabled: bool,
    ) -> AppResult<()> {
        let user = actor.require_user()?;
        repos::notifications::set_preference(&self.db, user, topic, channel, enabled).await?;
        Ok(())
    }

    /// Periodic clean-up; safe to run on several instances at once.
    pub async fn delete_old_notifications(&self) -> AppResult<u64> {
        let before = Utc::now() - Duration::days(KEEP_DAYS);
        repos::deliveries::clean(&self.db, before).await?;
        Ok(repos::notifications::delete_older_than(&self.db, before).await?)
    }
}
