use application::library::{ReadingStats, ViewerWorkState};
use async_graphql::{Context, Object, SimpleObject};
use domain::library::{Favorite, HistoryEntry, LibraryEntry, ReadingProgress};
use uuid::Uuid;

use super::{content::ChapterNode, enums::LibraryStatus, work::WorkNode};
use crate::{
    context::CtxExt,
    error::GqlResult,
    loaders::{load_err, ChapterKey, WorkKey},
    scalars::DateTime,
};

/// Loads a work if the caller may still see it.
pub async fn visible_work(ctx: &Context<'_>, id: Uuid) -> GqlResult<Option<WorkNode>> {
    let work = ctx
        .loaders()
        .catalog
        .load_one(WorkKey(id))
        .await
        .map_err(load_err)?;
    Ok(work
        .filter(|w| ctx.app().can_view_work(ctx.actor(), w))
        .map(WorkNode))
}

/// Loads a chapter if it is still published (or the caller manages chapters).
pub async fn visible_chapter(ctx: &Context<'_>, id: Uuid) -> GqlResult<Option<ChapterNode>> {
    let chapter = ctx
        .loaders()
        .catalog
        .load_one(ChapterKey(id))
        .await
        .map_err(load_err)?;
    let manage = ctx.actor().has(domain::Permission::ChaptersManage);
    Ok(chapter
        .filter(|c| {
            manage
                || (c.deleted_at.is_none()
                    && c.publication_status == domain::content::ChapterStatus::Published)
        })
        .map(ChapterNode))
}

pub struct LibraryEntryNode(pub LibraryEntry);

#[Object(name = "LibraryEntry")]
impl LibraryEntryNode {
    async fn status(&self) -> LibraryStatus {
        self.0.status.into()
    }
    async fn added_at(&self) -> DateTime {
        self.0.added_at
    }
    async fn updated_at(&self) -> DateTime {
        self.0.updated_at
    }
    async fn work(&self, ctx: &Context<'_>) -> GqlResult<Option<WorkNode>> {
        visible_work(ctx, self.0.work_id).await
    }
}

pub struct FavoriteNode(pub Favorite);

#[Object(name = "Favorite")]
impl FavoriteNode {
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn work(&self, ctx: &Context<'_>) -> GqlResult<Option<WorkNode>> {
        visible_work(ctx, self.0.work_id).await
    }
}

pub struct ReadingProgressNode(pub ReadingProgress);

#[Object(name = "ReadingProgress")]
impl ReadingProgressNode {
    /// 1-based page within the chapter.
    async fn page_number(&self) -> i32 {
        self.0.page_number
    }
    async fn completed(&self) -> bool {
        self.0.completed
    }
    /// Client timestamp of the winning update (used for conflict resolution).
    async fn client_updated_at(&self) -> DateTime {
        self.0.client_updated_at
    }
    async fn device_id(&self) -> Option<&str> {
        self.0.device_id.as_deref()
    }
    /// Incremented on every applied update.
    async fn version(&self) -> i64 {
        self.0.version
    }
    async fn updated_at(&self) -> DateTime {
        self.0.updated_at
    }
    /// `null` if the chapter is no longer available.
    async fn chapter(&self, ctx: &Context<'_>) -> GqlResult<Option<ChapterNode>> {
        visible_chapter(ctx, self.0.chapter_id).await
    }
    async fn work(&self, ctx: &Context<'_>) -> GqlResult<Option<WorkNode>> {
        visible_work(ctx, self.0.work_id).await
    }
}

pub struct HistoryEntryNode(pub HistoryEntry);

#[Object(name = "ReadingHistoryEntry")]
impl HistoryEntryNode {
    async fn page_number(&self) -> i32 {
        self.0.page_number
    }
    async fn completed(&self) -> bool {
        self.0.completed
    }
    async fn first_read_at(&self) -> DateTime {
        self.0.first_read_at
    }
    async fn last_read_at(&self) -> DateTime {
        self.0.last_read_at
    }
    async fn chapter(&self, ctx: &Context<'_>) -> GqlResult<Option<ChapterNode>> {
        visible_chapter(ctx, self.0.chapter_id).await
    }
    async fn work(&self, ctx: &Context<'_>) -> GqlResult<Option<WorkNode>> {
        visible_work(ctx, self.0.work_id).await
    }
}

/// Signed-in user's state for one chapter.
#[derive(SimpleObject)]
#[graphql(name = "ChapterReadState")]
pub struct ChapterReadStateNode {
    pub page_number: i32,
    pub completed: bool,
    pub last_read_at: DateTime,
}

impl From<HistoryEntry> for ChapterReadStateNode {
    fn from(h: HistoryEntry) -> Self {
        Self {
            page_number: h.page_number,
            completed: h.completed,
            last_read_at: h.last_read_at,
        }
    }
}

/// Signed-in user's state for one work.
pub struct WorkViewerStateNode(pub ViewerWorkState);

#[Object(name = "WorkViewerState")]
impl WorkViewerStateNode {
    async fn in_library(&self) -> bool {
        self.0.library.is_some()
    }
    async fn library_status(&self) -> Option<LibraryStatus> {
        self.0.library.as_ref().map(|e| e.status.into())
    }
    async fn is_favorite(&self) -> bool {
        self.0.favorite
    }
    /// Whether the user silenced the notifications of this work.
    async fn notifications_muted(&self) -> bool {
        self.0.muted
    }
    /// The user's own rating of the work.
    async fn rating(&self) -> Option<i32> {
        self.0.rating.map(i32::from)
    }
    /// Whether the user may rate the work (finished a chapter, or already rated).
    async fn can_rate(&self) -> bool {
        self.0.can_rate
    }
    async fn progress(&self) -> Option<ReadingProgressNode> {
        self.0.progress.clone().map(ReadingProgressNode)
    }
}

#[derive(SimpleObject)]
#[graphql(name = "ProgressUpdatePayload")]
pub struct ProgressPayload {
    /// Authoritative server state after the update.
    pub progress: ReadingProgressNode,
    /// `false` when the update was a duplicate or older than the stored
    /// progress (e.g. from another device); the client should adopt `progress`.
    pub applied: bool,
}

#[derive(SimpleObject)]
#[graphql(name = "LibraryCounts")]
pub struct LibraryCounts {
    pub total: i64,
    pub reading: i64,
    pub plan_to_read: i64,
    pub completed: i64,
    pub on_hold: i64,
    pub dropped: i64,
}

#[derive(SimpleObject)]
#[graphql(name = "ReadingStats")]
pub struct ReadingStatsNode {
    pub chapters_completed: i64,
    pub chapters_started: i64,
    pub works_started: i64,
    /// Approximate pages read (completed chapters count all their pages).
    pub pages_read: i64,
    pub favorites: i64,
    pub library: LibraryCounts,
    pub last_read_at: Option<DateTime>,
    /// Days with reading activity in the last 30 days.
    pub active_days_last_30: i64,
}

impl From<ReadingStats> for ReadingStatsNode {
    fn from(s: ReadingStats) -> Self {
        Self {
            chapters_completed: s.chapters_completed,
            chapters_started: s.chapters_started,
            works_started: s.works_started,
            pages_read: s.pages_read,
            favorites: s.favorites,
            library: LibraryCounts {
                total: s.library_total,
                reading: s.reading,
                plan_to_read: s.plan_to_read,
                completed: s.completed,
                on_hold: s.on_hold,
                dropped: s.dropped,
            },
            last_read_at: s.last_read_at,
            active_days_last_30: s.active_days_30,
        }
    }
}
