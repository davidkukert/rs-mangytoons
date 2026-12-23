//! The signed-in user's library, favorites, reading progress, history and
//! stats. Every operation is scoped to the actor's own account: there is no
//! way to address another user's data.

use std::collections::HashMap;

use chrono::{Duration, Utc};
use domain::{
    library::{
        should_apply_progress, Favorite, HistoryEntry, LibraryEntry, LibraryStatus, ReadingProgress,
    },
    Timestamp,
};
use infrastructure::repos::{self, library::ProgressWrite};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    Actor, App, AppError, AppResult,
};

pub use infrastructure::repos::library::{LibrarySort, ReadingStats};

/// Client clocks may run ahead; updates further in the future are clamped.
const MAX_CLOCK_SKEW_SECS: i64 = 300;

/// Library cursor: the sort it belongs to, the sort key and the work id.
#[derive(Serialize, Deserialize)]
struct LibraryCursor {
    s: String,
    v: String,
    id: Uuid,
}

#[derive(Debug, Clone)]
pub struct ProgressInput {
    pub chapter_id: Uuid,
    pub page_number: i32,
    pub completed: bool,
    pub client_updated_at: Timestamp,
    pub device_id: Option<String>,
}

/// Result of a progress update. `applied` is false when the request was a
/// duplicate or older than what is stored; `progress` is always the
/// authoritative server state.
#[derive(Debug, Clone)]
pub struct ProgressOutcome {
    pub progress: ReadingProgress,
    pub applied: bool,
}

/// What the viewer has recorded for a work.
#[derive(Debug, Clone, Default)]
pub struct ViewerWorkState {
    pub library: Option<LibraryEntry>,
    pub favorite: bool,
    pub muted: bool,
    pub progress: Option<ReadingProgress>,
    pub rating: Option<i16>,
    pub can_rate: bool,
}

impl App {
    /// Ensures the work is readable by the actor.
    pub(crate) async fn readable_work(
        &self,
        actor: &Actor,
        work_id: Uuid,
    ) -> AppResult<domain::catalog::Work> {
        self.get_work(actor, work_id)
            .await?
            .ok_or(AppError::NotFound("work"))
    }

    // ----- library -----------------------------------------------------------

    pub async fn set_library_status(
        &self,
        actor: &Actor,
        work_id: Uuid,
        status: LibraryStatus,
    ) -> AppResult<LibraryEntry> {
        let user = actor.require_user()?;
        self.readable_work(actor, work_id).await?;
        Ok(repos::library::upsert_entry(&self.db, user, work_id, status).await?)
    }

    /// Idempotent: removing an absent entry succeeds with `false`.
    pub async fn remove_from_library(&self, actor: &Actor, work_id: Uuid) -> AppResult<bool> {
        let user = actor.require_user()?;
        Ok(repos::library::remove_entry(&self.db, user, work_id).await?)
    }

    pub async fn my_library(
        &self,
        actor: &Actor,
        status: Option<LibraryStatus>,
        sort: LibrarySort,
        page: PageRequest,
    ) -> AppResult<Page<LibraryEntry>> {
        let user = actor.require_user()?;
        let size = page.size()?;
        let tag = format!("{sort:?}");
        let after = match page.cursor::<LibraryCursor>()? {
            Some(c) if c.s != tag => {
                return Err(AppError::validation(
                    "after",
                    "cursor does not match sort order",
                ))
            }
            Some(c) => Some((c.v, c.id)),
            None => None,
        };
        let rows =
            repos::library::list_entries(&self.db, user, status, sort, after, size + 1).await?;
        let total = repos::library::count_entries(&self.db, user, status).await?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |r| {
                encode_cursor(&LibraryCursor {
                    s: tag.clone(),
                    v: r.sort_key.clone(),
                    id: r.entry.work_id,
                })
            },
            |r| r.entry,
        ))
    }

    // ----- favorites ---------------------------------------------------------

    pub async fn add_favorite(&self, actor: &Actor, work_id: Uuid) -> AppResult<Favorite> {
        let user = actor.require_user()?;
        self.readable_work(actor, work_id).await?;
        Ok(repos::library::add_favorite(&self.db, user, work_id).await?)
    }

    pub async fn remove_favorite(&self, actor: &Actor, work_id: Uuid) -> AppResult<bool> {
        let user = actor.require_user()?;
        Ok(repos::library::remove_favorite(&self.db, user, work_id).await?)
    }

    pub async fn my_favorites(
        &self,
        actor: &Actor,
        page: PageRequest,
    ) -> AppResult<Page<Favorite>> {
        let user = actor.require_user()?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let rows = repos::library::list_favorites(&self.db, user, after, size + 1).await?;
        let total = repos::library::count_favorites(&self.db, user).await?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |f| encode_cursor(&TimeCursor(f.created_at, f.work_id)),
            |f| f,
        ))
    }

    pub async fn favorite_counts(&self, work_ids: &[Uuid]) -> AppResult<HashMap<Uuid, i64>> {
        Ok(repos::library::favorite_counts(&self.db, work_ids).await?)
    }

    // ----- progress ----------------------------------------------------------

    /// Saves the reading position. Safe to retry: duplicates and stale
    /// updates (older `client_updated_at`, e.g. from another device that
    /// was offline) do not overwrite newer progress. History is always
    /// recorded.
    pub async fn update_reading_progress(
        &self,
        actor: &Actor,
        input: ProgressInput,
    ) -> AppResult<ProgressOutcome> {
        let user = actor.require_user()?;
        if let Some(d) = &input.device_id {
            if d.is_empty() || d.chars().count() > 64 {
                return Err(AppError::validation(
                    "deviceId",
                    "must have 1 to 64 characters",
                ));
            }
        }
        let chapter = self
            .get_chapter(actor, input.chapter_id)
            .await?
            .ok_or(AppError::NotFound("chapter"))?;
        self.readable_work(actor, chapter.work_id).await?;
        let max_page = chapter.page_count.max(1);
        if input.page_number < 1 || input.page_number > max_page {
            return Err(AppError::validation(
                "pageNumber",
                &format!("must be between 1 and {max_page}"),
            ));
        }
        let now = Utc::now();
        let client_at = input
            .client_updated_at
            .min(now + Duration::seconds(MAX_CLOCK_SKEW_SECS));

        let mut tx = self.db.begin().await?;
        let stored = repos::library::lock_progress(&mut tx, user, chapter.work_id).await?;
        let duplicate = stored.as_ref().is_some_and(|p| {
            p.chapter_id == chapter.id
                && p.page_number == input.page_number
                && p.completed == input.completed
        });
        let wanted = should_apply_progress(
            stored.as_ref(),
            client_at,
            chapter.id,
            input.page_number,
            input.completed,
        );
        let written = if wanted {
            repos::library::write_progress(
                &mut tx,
                &ProgressWrite {
                    user_id: user,
                    work_id: chapter.work_id,
                    chapter_id: chapter.id,
                    page_number: input.page_number,
                    completed: input.completed,
                    client_updated_at: client_at,
                    device_id: input.device_id.as_deref(),
                },
            )
            .await?
        } else {
            None
        };
        let recorded = repos::library::record_history(
            &mut tx,
            user,
            chapter.work_id,
            chapter.id,
            input.page_number,
            input.completed,
            written.is_some() || duplicate,
        )
        .await?;
        if recorded.first {
            repos::library::increment_views(&mut tx, chapter.work_id).await?;
        }
        if recorded.first_today || recorded.finished {
            repos::stats::count_reading(
                &mut *tx,
                chapter.id,
                false,
                recorded.first_today,
                recorded.finished,
            )
            .await?;
        }
        repos::notifications::mark_chapter_read(&mut *tx, user, chapter.id).await?;
        let outcome = match (written, stored) {
            (Some(p), _) => ProgressOutcome {
                progress: p,
                applied: true,
            },
            (None, Some(p)) => ProgressOutcome {
                progress: p,
                applied: false,
            },
            (None, None) => {
                // lost a race with a concurrent newer first write: reread
                let p = repos::library::lock_progress(&mut tx, user, chapter.work_id)
                    .await?
                    .ok_or_else(|| AppError::internal("progress vanished"))?;
                ProgressOutcome {
                    progress: p,
                    applied: false,
                }
            }
        };
        tx.commit().await?;
        Ok(outcome)
    }

    pub async fn progress_for_works(
        &self,
        user: Uuid,
        work_ids: &[Uuid],
    ) -> AppResult<Vec<ReadingProgress>> {
        Ok(repos::library::progress_for(&self.db, user, work_ids).await?)
    }

    pub async fn reset_progress(&self, actor: &Actor, work_id: Uuid) -> AppResult<bool> {
        let user = actor.require_user()?;
        let mut tx = self.db.begin().await?;
        let removed = repos::library::delete_progress(&mut *tx, user, work_id).await?;
        repos::library::clear_history(&mut *tx, user, Some(work_id)).await?;
        tx.commit().await?;
        Ok(removed)
    }

    /// Works in progress, most recently read first.
    pub async fn continue_reading(
        &self,
        actor: &Actor,
        limit: i32,
    ) -> AppResult<Vec<ReadingProgress>> {
        let user = actor.require_user()?;
        Ok(repos::library::recent_progress(&self.db, user, limit.clamp(1, 50) as i64).await?)
    }

    // ----- history -----------------------------------------------------------

    pub async fn my_history(
        &self,
        actor: &Actor,
        work_id: Option<Uuid>,
        page: PageRequest,
    ) -> AppResult<Page<HistoryEntry>> {
        let user = actor.require_user()?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let rows = repos::library::list_history(&self.db, user, work_id, after, size + 1).await?;
        let total = repos::library::count_history(&self.db, user, work_id).await?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |h| encode_cursor(&TimeCursor(h.last_read_at, h.chapter_id)),
            |h| h,
        ))
    }

    pub async fn clear_history(&self, actor: &Actor, work_id: Option<Uuid>) -> AppResult<u64> {
        let user = actor.require_user()?;
        Ok(repos::library::clear_history(&self.db, user, work_id).await?)
    }

    pub async fn history_for_chapters(
        &self,
        user: Uuid,
        chapter_ids: &[Uuid],
    ) -> AppResult<Vec<HistoryEntry>> {
        Ok(repos::library::history_for_chapters(&self.db, user, chapter_ids).await?)
    }

    // ----- viewer state, stats, recommendations ------------------------------

    /// Library/favorite/progress state of `user` for several works (batch).
    pub async fn viewer_states(
        &self,
        user: Uuid,
        work_ids: &[Uuid],
    ) -> AppResult<HashMap<Uuid, ViewerWorkState>> {
        let entries = repos::library::entries_for(&self.db, user, work_ids).await?;
        let favorites = repos::library::favorites_for(&self.db, user, work_ids).await?;
        let progress = repos::library::progress_for(&self.db, user, work_ids).await?;
        let muted = repos::notifications::muted_among(&self.db, user, work_ids).await?;
        let ratings = repos::ratings::states_for(&self.db, user, work_ids).await?;
        let mut out: HashMap<Uuid, ViewerWorkState> = work_ids
            .iter()
            .map(|id| (*id, ViewerWorkState::default()))
            .collect();
        for e in entries {
            let id = e.work_id;
            out.entry(id).or_default().library = Some(e);
        }
        for w in favorites {
            out.entry(w).or_default().favorite = true;
        }
        for w in muted {
            out.entry(w).or_default().muted = true;
        }
        for (w, score, finished) in ratings {
            let state = out.entry(w).or_default();
            state.rating = score;
            state.can_rate = finished || score.is_some();
        }
        for p in progress {
            let id = p.work_id;
            out.entry(id).or_default().progress = Some(p);
        }
        Ok(out)
    }

    pub async fn reading_stats(&self, actor: &Actor) -> AppResult<ReadingStats> {
        let user = actor.require_user()?;
        Ok(repos::library::stats(&self.db, user).await?)
    }

    /// Personalized suggestions (by shared genres/tags); popular works for
    /// anonymous users or users without history.
    pub async fn recommended_works(
        &self,
        actor: &Actor,
        limit: i32,
    ) -> AppResult<Vec<domain::catalog::Work>> {
        let limit = limit.clamp(1, 50) as i64;
        let ids = match actor.user_id {
            Some(user) => repos::library::recommendations(&self.db, user, limit)
                .await?
                .into_iter()
                .map(|r| r.work_id)
                .collect(),
            None => repos::library::popular(&self.db, limit).await?,
        };
        let mut works = repos::works::find_many(&self.db, &ids).await?;
        works.retain(|w| w.is_publicly_visible());
        works.sort_by_key(|w| ids.iter().position(|id| *id == w.id));
        Ok(works)
    }
}
