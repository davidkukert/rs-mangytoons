use async_graphql::{Context, Object, SimpleObject, ID};
use domain::notification::Notification;

use super::{
    content::ChapterNode,
    enums::{NotificationChannel, NotificationKind, NotificationTopic},
    library::{visible_chapter, visible_work},
    reading_list::ReadingListNode,
    work::WorkNode,
};
use crate::{
    context::CtxExt,
    error::GqlResult,
    loaders::{load_err, ListKey, UserKey},
    scalars::{id_of, DateTime},
};

pub struct NotificationNode(pub Notification);

#[derive(SimpleObject)]
pub struct NotificationPreference {
    pub topic: NotificationTopic,
    pub channel: NotificationChannel,
    pub enabled: bool,
}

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
    /// The comment of the viewer that was answered.
    async fn comment_id(&self) -> Option<ID> {
        self.0.thread_id.map(id_of)
    }
    /// Display name of who caused it.
    async fn actor(&self, ctx: &Context<'_>) -> GqlResult<Option<String>> {
        let Some(id) = self.0.actor_id else {
            return Ok(None);
        };
        let user = ctx
            .loaders()
            .users
            .load_one(UserKey(id))
            .await
            .map_err(load_err)?;
        Ok(user.map(|u| u.display_name))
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
