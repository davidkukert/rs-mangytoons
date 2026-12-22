use application::PageRequest;
use async_graphql::{Context, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::parse_id,
    types::{
        enums::{NotificationChannel, NotificationTopic},
        notification::{NotificationNode, NotificationPreference},
        pagination::Connection,
    },
};

#[derive(Default)]
pub struct NotificationQuery;

#[Object]
impl NotificationQuery {
    /// New chapters of the works the signed-in user reads ("reading" in the
    /// library) or favorited, reported problems that were resolved, decisions
    /// about their lists and answers to their comments, newest first. Kept for 90 days.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn my_notifications(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<NotificationNode>> {
        let page = ctx
            .app()
            .my_notifications(ctx.actor(), PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, NotificationNode))
    }

    /// What the signed-in user wants to be told about, and where.
    async fn notification_preferences(
        &self,
        ctx: &Context<'_>,
    ) -> GqlResult<Vec<NotificationPreference>> {
        let list = ctx
            .app()
            .notification_preferences(ctx.actor())
            .await
            .gql()?;
        Ok(list
            .into_iter()
            .map(|(topic, channel, enabled)| NotificationPreference {
                topic: topic.into(),
                channel: channel.into(),
                enabled,
            })
            .collect())
    }

    async fn unread_notification_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        ctx.app().unread_notification_count(ctx.actor()).await.gql()
    }
}

#[derive(Default)]
pub struct NotificationMutation;

#[Object]
impl NotificationMutation {
    /// At most 100 ids. Returns how many were unread (idempotent). Reading a
    /// chapter also marks its notification.
    async fn mark_notifications_read(&self, ctx: &Context<'_>, ids: Vec<ID>) -> GqlResult<i64> {
        let ids = ids
            .iter()
            .map(|id| parse_id(id, "ids"))
            .collect::<GqlResult<Vec<_>>>()?;
        Ok(ctx
            .app()
            .mark_notifications_read(ctx.actor(), &ids)
            .await
            .gql()? as i64)
    }

    /// Returns how many were unread (idempotent).
    async fn mark_all_notifications_read(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        Ok(ctx
            .app()
            .mark_all_notifications_read(ctx.actor())
            .await
            .gql()? as i64)
    }

    /// Applies to new notices. Returns the new state (idempotent).
    async fn set_notification_preference(
        &self,
        ctx: &Context<'_>,
        topic: NotificationTopic,
        channel: NotificationChannel,
        enabled: bool,
    ) -> GqlResult<bool> {
        ctx.app()
            .set_notification_preference(ctx.actor(), topic.into(), channel.into(), enabled)
            .await
            .gql()?;
        Ok(enabled)
    }

    /// Stops or resumes notifications about one work. Returns the new state
    /// (idempotent).
    async fn set_work_muted(&self, ctx: &Context<'_>, work_id: ID, muted: bool) -> GqlResult<bool> {
        ctx.app()
            .set_work_muted(ctx.actor(), parse_id(&work_id, "workId")?, muted)
            .await
            .gql()
    }
}
