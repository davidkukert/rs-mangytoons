use application::PageRequest;
use async_graphql::{Context, InputObject, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::parse_id,
    types::{
        delivery::{DeliveryOptionsNode, DeliveryOverviewNode, DeliveryProblem},
        pagination::Connection,
    },
};

#[derive(Default)]
pub struct DeliveryQuery;

#[Object]
impl DeliveryQuery {
    /// Where the signed-in user can get notices besides the bell.
    async fn delivery_options(&self, ctx: &Context<'_>) -> GqlResult<DeliveryOptionsNode> {
        Ok(ctx.app().delivery_options(ctx.actor()).await.gql()?.into())
    }

    /// Requires `deliveries.manage`.
    async fn delivery_overview(&self, ctx: &Context<'_>) -> GqlResult<DeliveryOverviewNode> {
        Ok(ctx.app().delivery_overview(ctx.actor()).await.gql()?.into())
    }

    /// What failed or waits for another attempt, the latest first. Requires
    /// `deliveries.manage`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn delivery_problems(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<DeliveryProblem>> {
        let page = ctx
            .app()
            .delivery_problems(ctx.actor(), PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, DeliveryProblem::from))
    }
}

/// `PushSubscription.toJSON()` of the browser.
#[derive(InputObject)]
pub struct PushBrowserInput {
    pub endpoint: String,
    #[graphql(name = "p256dh")]
    pub p256dh: String,
    pub auth: String,
}

#[derive(Default)]
pub struct DeliveryMutation;

#[Object]
impl DeliveryMutation {
    /// This browser gets push messages until the session ends. The topics are
    /// chosen in `setNotificationPreference`.
    async fn save_push_browser(
        &self,
        ctx: &Context<'_>,
        input: PushBrowserInput,
    ) -> GqlResult<bool> {
        ctx.app()
            .save_push_browser(ctx.actor(), &input.endpoint, &input.p256dh, &input.auth)
            .await
            .gql()?;
        Ok(true)
    }

    async fn remove_push_browser(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app().remove_push_browser(ctx.actor()).await.gql()?;
        Ok(true)
    }

    /// Sends a link to the address of the account. Nothing else is sent there
    /// before it is used.
    async fn send_email_confirmation(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app().send_email_confirmation(ctx.actor()).await.gql()?;
        Ok(true)
    }

    /// Without signing in. `false`: the link expired or was replaced.
    async fn confirm_email(&self, ctx: &Context<'_>, token: String) -> GqlResult<bool> {
        ctx.app().confirm_email(&token).await.gql()
    }

    /// The link of a digest, without signing in: no more e-mails about
    /// notices. `false`: the link is not valid any more.
    async fn unsubscribe_emails(&self, ctx: &Context<'_>, token: String) -> GqlResult<bool> {
        ctx.app().unsubscribe_emails(&token).await.gql()
    }

    /// Puts something that failed back in the queue. Requires
    /// `deliveries.manage`.
    async fn retry_delivery(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().retry_delivery(ctx.actor(), id).await.gql()?;
        Ok(true)
    }

    /// Sends a message to the address of the viewer and returns the error of
    /// the mail server, or `null` when it was accepted. Requires
    /// `deliveries.manage`.
    async fn send_test_email(&self, ctx: &Context<'_>) -> GqlResult<Option<String>> {
        ctx.app().send_test_email(ctx.actor()).await.gql()
    }
}
