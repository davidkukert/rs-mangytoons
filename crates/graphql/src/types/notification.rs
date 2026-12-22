use async_graphql::{Context, Object, ID};
use domain::notification::Notification;

use super::{
    content::ChapterNode,
    enums::NotificationKind,
    library::{visible_chapter, visible_work},
    reading_list::ReadingListNode,
    work::WorkNode,
};
use crate::{
    context::CtxExt,
    error::GqlResult,
    loaders::{load_err, ListKey},
    scalars::DateTime,
};

pub struct NotificationNode(pub Notification);

/// A notice about a chapter or a list.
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
        match self.0.chapter_id {
            Some(id) => visible_chapter(ctx, id).await,
            None => Ok(None),
        }
    }
    async fn work(&self, ctx: &Context<'_>) -> GqlResult<Option<WorkNode>> {
        match self.0.work_id {
            Some(id) => visible_work(ctx, id).await,
            None => Ok(None),
        }
    }
    /// The list the notice is about, while the viewer can open it.
    async fn list(&self, ctx: &Context<'_>) -> GqlResult<Option<ReadingListNode>> {
        let Some(id) = self.0.list_id else {
            return Ok(None);
        };
        let list = ctx
            .loaders()
            .catalog
            .load_one(ListKey(id))
            .await
            .map_err(load_err)?;
        Ok(list
            .filter(|l| ctx.app().may_see_list(ctx.actor(), l))
            .map(ReadingListNode))
    }
}
