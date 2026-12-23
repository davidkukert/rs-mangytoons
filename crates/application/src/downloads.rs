//! Offline reading, for subscribers. The browser keeps the pages; here is
//! only who may have them.

use domain::{Permission, Timestamp};
use infrastructure::repos;
use serde_json::json;
use uuid::Uuid;

use crate::{audit, rate_limit::policy, Actor, App, AppError, AppResult};

pub const MAX_CHECK: usize = 500;

/// What the browser may go on keeping.
#[derive(Debug, Clone)]
pub struct DownloadCheck {
    /// `None`: no subscription, nothing stays.
    pub access_until: Option<Timestamp>,
    pub allowed: Vec<Uuid>,
}

impl App {
    /// Whether the reader may keep chapters of the work.
    pub async fn can_download(&self, actor: &Actor, work: Uuid) -> AppResult<bool> {
        let Some(user) = actor.user_id else {
            return Ok(false);
        };
        let (allowed, access) = tokio::try_join!(
            repos::downloads::allowed(&self.db, work),
            repos::billing::access_until(&self.db, user),
        )?;
        Ok(allowed == Some(true) && access.is_some())
    }

    pub async fn check_downloads(
        &self,
        actor: &Actor,
        chapters: &[Uuid],
    ) -> AppResult<DownloadCheck> {
        let user = actor.require_user()?;
        if chapters.len() > MAX_CHECK {
            return Err(AppError::validation("chapterIds", "at most 500"));
        }
        let access_until = repos::billing::access_until(&self.db, user).await?;
        let allowed = match access_until {
            Some(_) => repos::downloads::still_allowed(&self.db, chapters).await?,
            None => Vec::new(),
        };
        Ok(DownloadCheck {
            access_until,
            allowed,
        })
    }

    /// The image of a page and its type. With `width`, the narrowest copy at
    /// least that wide, if there is one.
    pub async fn download_page(
        &self,
        actor: &Actor,
        chapter: Uuid,
        number: i32,
        width: Option<i32>,
    ) -> AppResult<(Vec<u8>, String)> {
        let user = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("download:{user}"), policy::DOWNLOADS_PER_USER)?;
        if repos::billing::access_until(&self.db, user)
            .await?
            .is_none()
        {
            return Err(AppError::Forbidden);
        }
        let page = repos::downloads::page(&self.db, chapter, number)
            .await?
            .ok_or(AppError::NotFound("page"))?;
        let copy = width.and_then(|w| page.media.variants.iter().find(|v| v.width >= w));
        let (key, content_type) = match copy {
            Some(v) => (&v.storage_key, &v.content_type),
            None => (&page.media.storage_key, &page.media.content_type),
        };
        let bytes = self.storage.get(key).await.map_err(AppError::internal)?;
        Ok((bytes, content_type.clone()))
    }

    pub async fn downloads_allowed(&self, actor: &Actor, work: Uuid) -> AppResult<bool> {
        actor.require(Permission::WorksManage)?;
        repos::downloads::allowed(&self.db, work)
            .await?
            .ok_or(AppError::NotFound("work"))
    }

    /// Forbidding also removes what readers have, the next time they are online.
    pub async fn set_downloads_allowed(
        &self,
        actor: &Actor,
        work: Uuid,
        allowed: bool,
    ) -> AppResult<()> {
        actor.require(Permission::WorksManage)?;
        let mut tx = self.db.begin().await?;
        repos::downloads::allowed(&mut *tx, work)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        if repos::downloads::set_allowed(&mut *tx, work, allowed).await? {
            let change = json!({ "allowed": { "from": !allowed, "to": allowed } });
            audit::record(
                &mut *tx,
                actor,
                "work.downloads_changed",
                "work",
                Some(work),
                change,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
