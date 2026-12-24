use application::{billing::PlanInput, coins::PackageInput, PageRequest};
use async_graphql::{Context, InputObject, Object, SimpleObject, ID};
use domain::billing::{BillingSettings, PaidChapters};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::parse_id,
    types::{
        billing::{
            BalanceNode, BillingSettingsNode, BillingTotals, CoinEntryNode, CoinPackageNode,
            CourtesyNode, DonationNode, OfferNode, OpenedChapterNode, OrderNode, PaidChaptersNode,
            PlanNode, ReaderCoins, SaleNode, SiteParts, SubscriptionNode, WalletNode,
        },
        content::ChapterNode,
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

    /// The parts of the site that are on now.
    async fn site_parts(&self, ctx: &Context<'_>) -> GqlResult<SiteParts> {
        Ok(ctx.app().site_parts().await.gql()?.into())
    }

    /// Whether a donation arrived.
    async fn donation_paid(&self, ctx: &Context<'_>, reference: String) -> GqlResult<bool> {
        ctx.app().donation_paid(ctx.actor(), &reference).await.gql()
    }

    async fn my_subscription(&self, ctx: &Context<'_>) -> GqlResult<SubscriptionNode> {
        Ok(ctx.app().my_subscription(ctx.actor()).await.gql()?.into())
    }

    async fn my_coins(&self, ctx: &Context<'_>) -> GqlResult<WalletNode> {
        Ok(ctx.app().my_coins(ctx.actor()).await.gql()?.into())
    }

    /// What happened to the coins of the viewer, the latest first.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn my_coin_entries(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<CoinEntryNode>> {
        let page = PageRequest::new(first, after);
        let page = ctx.app().my_coin_entries(ctx.actor(), page).await.gql()?;
        Ok(Connection::from_page(page, CoinEntryNode::from))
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

    /// How the new chapters of the work are sold (`null`: they are free).
    async fn paid_chapters(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
    ) -> GqlResult<Option<PaidChaptersNode>> {
        let id = parse_id(&work_id, "workId")?;
        let paid = ctx.app().paid_chapters(ctx.actor(), id).await.gql()?;
        Ok(paid.map(Into::into))
    }

    /// Also the ones not on sale.
    async fn coin_packages(&self, ctx: &Context<'_>) -> GqlResult<Vec<CoinPackageNode>> {
        let all = ctx.app().all_packages(ctx.actor()).await.gql()?;
        Ok(all.into_iter().map(Into::into).collect())
    }

    /// The coins of a person, by username.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn reader_coins(
        &self,
        ctx: &Context<'_>,
        username: String,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<ReaderCoins> {
        let page = PageRequest::new(first, after);
        let app = ctx.app();
        let (balance, page) = app.coins_of(ctx.actor(), &username, page).await.gql()?;
        Ok(ReaderCoins {
            balance: balance.into(),
            entries: Connection::from_page(page, CoinEntryNode::from),
        })
    }

    /// Chapters most opened with coins in the last 30 days.
    async fn most_opened_chapters(&self, ctx: &Context<'_>) -> GqlResult<Vec<OpenedChapterNode>> {
        let all = ctx.app().most_opened(ctx.actor()).await.gql()?;
        Ok(all.into_iter().map(Into::into).collect())
    }
}

#[derive(InputObject)]
pub struct BillingSettingsInput {
    pub sales_enabled: bool,
    /// Omitted: stays as it is.
    pub donations_enabled: Option<bool>,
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

#[derive(InputObject)]
#[graphql(name = "CoinPackageInput")]
pub struct CoinPackageInputGql {
    /// Omitted for a new one.
    pub id: Option<ID>,
    pub name: String,
    pub coins: i32,
    pub price_cents: i32,
    pub is_active: bool,
}

#[derive(InputObject)]
pub struct PaidChaptersInput {
    /// Free for everyone after these days (`null`: when someone frees them).
    pub days: Option<i32>,
    /// Price of each one (`null`: only for subscribers).
    pub coins: Option<i32>,
    /// The owner of the work allows paid use.
    pub authorized: bool,
}

#[derive(SimpleObject)]
pub struct UnlockResult {
    pub chapter: ChapterNode,
    /// What is left.
    pub balance: BalanceNode,
}

#[derive(Default)]
pub struct BillingMutation;

#[Object]
impl BillingMutation {
    /// Starts a gift to the site, with or without an account. It gives nothing
    /// in return, and nothing about it is kept.
    async fn start_donation(
        &self,
        ctx: &Context<'_>,
        amount_cents: i32,
    ) -> GqlResult<DonationNode> {
        let donation = ctx.app().start_donation(ctx.actor(), amount_cents).await;
        Ok(donation.gql()?.into())
    }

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

    /// Starts a purchase of coins, or goes on with the same one.
    async fn buy_coins(
        &self,
        ctx: &Context<'_>,
        package_id: ID,
        accepts_terms: bool,
    ) -> GqlResult<OrderNode> {
        let id = parse_id(&package_id, "packageId")?;
        let order = ctx.app().buy_coins(ctx.actor(), id, accepts_terms).await;
        Ok(order.gql()?.into())
    }

    /// Opens a paid chapter for the viewer, for good. `coins`: the price the
    /// person agreed with. Repeating it doesn't charge again.
    async fn unlock_chapter(
        &self,
        ctx: &Context<'_>,
        id: ID,
        coins: i32,
    ) -> GqlResult<UnlockResult> {
        let id = parse_id(&id, "id")?;
        let done = ctx.app().unlock_chapter(ctx.actor(), id, coins).await;
        let (chapter, balance) = done.gql()?;
        Ok(UnlockResult {
            chapter: ChapterNode(chapter),
            balance: balance.into(),
        })
    }

    /// Asks the provider whether a purchase of the viewer was paid.
    async fn check_order(&self, ctx: &Context<'_>, id: ID) -> GqlResult<OrderNode> {
        let id = parse_id(&id, "id")?;
        Ok(ctx.app().check_order(ctx.actor(), id).await.gql()?.into())
    }

    /// Up to 7 days after paying: ends the access, or takes the coins if none
    /// is missing, and gives everything back.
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

    /// The parts of the site about money, and who sells. Requires `billing.manage`, like
    /// everything below.
    async fn save_billing_settings(
        &self,
        ctx: &Context<'_>,
        input: BillingSettingsInput,
    ) -> GqlResult<BillingSettingsNode> {
        let app = ctx.app();
        let donations_enabled = match input.donations_enabled {
            Some(on) => on,
            None => {
                app.billing_settings(ctx.actor())
                    .await
                    .gql()?
                    .donations_enabled
            }
        };
        let s = BillingSettings {
            sales_enabled: input.sales_enabled,
            donations_enabled,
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

    /// Ends the access or takes the coins, also the ones already used, and
    /// gives everything back, at any time.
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

    /// New chapters are paid; `null` turns it off and frees the ones waiting.
    async fn set_paid_chapters(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        input: Option<PaidChaptersInput>,
    ) -> GqlResult<bool> {
        let id = parse_id(&work_id, "workId")?;
        let authorized = input.as_ref().is_some_and(|i| i.authorized);
        let paid = input.map(|i| PaidChapters {
            days: i.days,
            coins: i.coins,
        });
        let app = ctx.app();
        app.set_paid_chapters(ctx.actor(), id, paid, authorized)
            .await
            .gql()?;
        Ok(true)
    }

    /// Makes published chapters paid, as the new ones are. Whoever had started
    /// one goes on reading it. Returns how many changed.
    async fn hold_chapters(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        chapter_ids: Vec<ID>,
    ) -> GqlResult<i32> {
        let work = parse_id(&work_id, "workId")?;
        let ids = chapter_ids
            .iter()
            .map(|i| parse_id(i, "chapterIds"))
            .collect::<Result<Vec<_>, _>>()?;
        let held = ctx.app().hold_chapters(ctx.actor(), work, &ids).await;
        Ok(held.gql()? as i32)
    }

    /// What was already sold keeps its coins and price.
    async fn save_coin_package(
        &self,
        ctx: &Context<'_>,
        input: CoinPackageInputGql,
    ) -> GqlResult<CoinPackageNode> {
        let input = PackageInput {
            id: input.id.map(|i| parse_id(&i, "id")).transpose()?,
            name: input.name,
            coins: input.coins,
            price_cents: input.price_cents,
            is_active: input.is_active,
        };
        let saved = ctx.app().save_package(ctx.actor(), input).await;
        Ok(saved.gql()?.into())
    }

    /// Gives coins to a person, or takes them when below zero. Returns what
    /// is left.
    async fn adjust_coins(
        &self,
        ctx: &Context<'_>,
        username: String,
        coins: i32,
        note: String,
    ) -> GqlResult<BalanceNode> {
        let app = ctx.app();
        let left = app.adjust_coins(ctx.actor(), &username, coins, &note).await;
        Ok(left.gql()?.into())
    }

    /// Everyone can read the chapter from now on.
    async fn free_chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().free_chapter(ctx.actor(), id).await.gql()?;
        Ok(true)
    }
}
