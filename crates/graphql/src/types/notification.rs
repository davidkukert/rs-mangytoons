use async_graphql::{Context, Object, ID};
use domain::notification::Notification;

use super::{
    content::ChapterNode,
    enums::NotificationKind,
    library::{visible_chapter, visible_work},
    work::WorkNode,
};
use crate::{error::GqlResult, scalars::DateTime};

pub struct NotificationNode(pub Notification);

/// A notice about a chapter.
#[Object(name = "Notification")]
impl NotificationNode {
    async fn id(&self) -> ID {
        self.0.id.into()
    }
    async fn kind(&self) -> NotificationKind {
        self.0.kind.into()
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    /// `null` while unread.
    async fn read_at(&self) -> Option<DateTime> {
        self.0.read_at
    }
    async fn chapter(&self, ctx: &Context<'_>) -> GqlResult<Option<ChapterNode>> {
        visible_chapter(ctx, self.0.chapter_id).await
    }
    async fn work(&self, ctx: &Context<'_>) -> GqlResult<Option<WorkNode>> {
        visible_work(ctx, self.0.work_id).await
    }
}
