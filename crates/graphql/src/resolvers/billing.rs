use application::{billing::PlanInput, PageRequest};
use async_graphql::{Context, InputObject, Object, ID};
use domain::billing::BillingSettings;

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::parse_id,
    types::{
        billing::{
            BillingSettingsNode, BillingTotals, CourtesyNode, OfferNode, OrderNode, PlanNode,
            SaleNode, SubscriptionNode,
        },
        enums::OrderStatus,
        pagination::Connection,
    },
};

#[derive(Default)]
pub struct BillingQuery;

#[Object]
impl BillingQuery {
    /// What can be bought, and from whom.
    async fn offer(&self, ctx: &Context<'_>) -> GqlResult<OfferNode> {
        Ok(ctx.app().offer().await.gql()?.into())
    }

    async fn my_subscription(&self, ctx: &Context<'_>) -> GqlResult<SubscriptionNode> {
        Ok(ctx.app().my_subscription(ctx.actor()).await.gql()?.into())
    }

    /// Requires `billing.manage`, like everything below.
    async fn billing_settings(&self, ctx: &Context<'_>) -> GqlResult<BillingSettingsNode> {
        Ok(ctx.app().billing_settings(ctx.actor()).await.gql()?.into())
    }

    /// Also the ones not on sale.
    async fn plans(&self, ctx: &Context<'_>) -> GqlResult<Vec<PlanNode>> {
        let plans = ctx.app().all_plans(ctx.actor()).await.gql()?;
        Ok(plans.into_iter().map(Into::into).collect())
    }

    async fn billing_totals(&self, ctx: &Context<'_>) -> GqlResult<BillingTotals> {
        Ok(ctx.app().billing_totals(ctx.actor()).await.gql()?.into())
    }

    /// What was paid, the latest first. `search`: a username or the number of
    /// a payment.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn sales(
        &self,
        ctx: &Context<'_>,
        status: Option<OrderStatus>,
        search: Option<String>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<SaleNode>> {
        let page = ctx
            .app()
            .sales(
                ctx.actor(),
                status.map(Into::into),
                search.as_deref().unwrap_or_default(),
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, SaleNode::from))
    }

    async fn courtesies(&self, ctx: &Context<'_>) -> GqlResult<Vec<CourtesyNode>> {
        let all = ctx.app().courtesies(ctx.actor()).await.gql()?;
        Ok(all.into_iter().map(Into::into).collect())
    }

    /// How many days new chapters of the work are only for subscribers.
    async fn early_access(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<Option<i32>> {
        let id = parse_id(&work_id, "workId")?;
        ctx.app().early_access(ctx.actor(), id).await.gql()
    }
}

#[derive(InputObject)]
pub struct BillingSettingsInput {
    pub sales_enabled: bool,
    pub seller_name: String,
    /// CPF or CNPJ.
    pub seller_document: String,
    pub seller_address: String,
    pub seller_email: String,
}

#[derive(InputObject)]
#[graphql(name = "PlanInput")]
pub struct PlanInputGql {
    /// Omitted for a new one.
    pub id: Option<ID>,
    pub name: String,
    pub days: i32,
    pub price_cents: i32,
    pub is_active: bool,
}

#[derive(Default)]
pub struct BillingMutation;

#[Object]
impl BillingMutation {
    /// Starts a purchase, or goes on with the same one. The person pays at
    /// `checkoutUrl`. `renew`: make the next charge before the access ends.
    async fn buy(
        &self,
        ctx: &Context<'_>,
        plan_id: ID,
        renew: bool,
        accepts_terms: bool,
    ) -> GqlResult<OrderNode> {
        let id = parse_id(&plan_id, "planId")?;
        let order = ctx.app().buy(ctx.actor(), id, renew, accepts_terms).await;
        Ok(order.gql()?.into())
    }

    /// Asks the provider whether a purchase of the viewer was paid.
    async fn check_order(&self, ctx: &Context<'_>, id: ID) -> GqlResult<OrderNode> {
        let id = parse_id(&id, "id")?;
        Ok(ctx.app().check_order(ctx.actor(), id).await.gql()?.into())
    }

    /// Up to 7 days after paying: ends the access and gives everything back.
    async fn regret_order(&self, ctx: &Context<'_>, id: ID) -> GqlResult<OrderNode> {
        let id = parse_id(&id, "id")?;
        Ok(ctx.app().regret_order(ctx.actor(), id).await.gql()?.into())
    }

    /// `null` turns the renewal off.
    async fn set_renewal(&self, ctx: &Context<'_>, plan_id: Option<ID>) -> GqlResult<bool> {
        let id = plan_id.map(|p| parse_id(&p, "planId")).transpose()?;
        ctx.app().set_renewal(ctx.actor(), id).await.gql()?;
        Ok(true)
    }

    /// Selling needs who sells filled in. Requires `billing.manage`, like
    /// everything below.
    async fn save_billing_settings(
        &self,
        ctx: &Context<'_>,
        input: BillingSettingsInput,
    ) -> GqlResult<BillingSettingsNode> {
        let s = BillingSettings {
            sales_enabled: input.sales_enabled,
            seller_name: input.seller_name,
            seller_document: input.seller_document,
            seller_address: input.seller_address,
            seller_email: input.seller_email,
        };
        let saved = ctx.app().save_billing_settings(ctx.actor(), s).await;
        Ok(saved.gql()?.into())
    }

    /// What was already sold keeps its days and price.
    async fn save_plan(&self, ctx: &Context<'_>, input: PlanInputGql) -> GqlResult<PlanNode> {
        let input = PlanInput {
            id: input.id.map(|i| parse_id(&i, "id")).transpose()?,
            name: input.name,
            days: input.days,
            price_cents: input.price_cents,
            is_active: input.is_active,
        };
        Ok(ctx.app().save_plan(ctx.actor(), input).await.gql()?.into())
    }

    /// Ends the access and gives everything back, at any time.
    async fn refund_order(
        &self,
        ctx: &Context<'_>,
        id: ID,
        reason: String,
    ) -> GqlResult<OrderNode> {
        let id = parse_id(&id, "id")?;
        let order = ctx.app().refund_order(ctx.actor(), id, &reason).await;
        Ok(order.gql()?.into())
    }

    /// Free access, after what the person already has.
    async fn grant_courtesy(
        &self,
        ctx: &Context<'_>,
        username: String,
        days: i32,
        note: String,
    ) -> GqlResult<bool> {
        let app = ctx.app();
        app.grant_courtesy(ctx.actor(), &username, days, &note)
            .await
            .gql()?;
        Ok(true)
    }

    async fn end_courtesy(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().end_courtesy(ctx.actor(), id).await.gql()?;
        Ok(true)
    }

    /// New chapters go first to subscribers for some days; `null` turns it
    /// off and frees the ones waiting. `authorized`: the owner of the work
    /// allows paid use.
    async fn set_early_access(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        days: Option<i32>,
        authorized: bool,
    ) -> GqlResult<bool> {
        let id = parse_id(&work_id, "workId")?;
        let app = ctx.app();
        app.set_early_access(ctx.actor(), id, days, authorized)
            .await
            .gql()?;
        Ok(true)
    }

    /// Everyone can read the chapter from now on.
    async fn free_chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().free_chapter(ctx.actor(), id).await.gql()?;
        Ok(true)
    }
}
