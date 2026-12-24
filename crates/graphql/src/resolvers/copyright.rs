use application::{copyright as app, PageRequest};
use async_graphql::{Context, InputObject, Object, SimpleObject, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{parse_id, DateTime},
    types::{
        copyright::{ClaimNode, TakedownNode},
        enums::{ClaimRole, ClaimStatus},
        pagination::Connection,
    },
};

#[derive(Default)]
pub struct CopyrightQuery;

#[Object]
impl CopyrightQuery {
    /// Requests in one state or, without it, the ones waiting for a decision
    /// (new or contested). Requires `copyright.manage`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn copyright_claims(
        &self,
        ctx: &Context<'_>,
        status: Option<ClaimStatus>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ClaimNode>> {
        let page = ctx
            .app()
            .copyright_claims(
                ctx.actor(),
                status.map(Into::into),
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, ClaimNode))
    }

    /// Requires `copyright.manage`.
    async fn waiting_claim_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        ctx.app().waiting_claim_count(ctx.actor()).await.gql()
    }

    /// What keeps a work, or chapters of it, down. Requires `works.manage` or
    /// `chapters.manage`.
    async fn takedowns(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<Vec<TakedownNode>> {
        let work = parse_id(&work_id, "workId")?;
        let list = ctx.app().takedowns(ctx.actor(), work).await.gql()?;
        Ok(list.into_iter().map(TakedownNode).collect())
    }
}

#[derive(InputObject)]
pub struct CopyrightClaimInput {
    #[graphql(validator(max_length = 200))]
    pub claimant: String,
    #[graphql(validator(max_length = 254))]
    pub email: String,
    pub role: ClaimRole,
    /// Required for `REPRESENTATIVE`.
    #[graphql(default, validator(max_length = 200))]
    pub holder: String,
    #[graphql(validator(max_length = 300))]
    pub work_slug: String,
    /// Like `1, 3-5`; empty for the whole work.
    #[graphql(default, validator(max_length = 500))]
    pub chapters: String,
    /// The original work and how to see that the person holds the rights.
    #[graphql(validator(max_length = 4000))]
    pub proof: String,
    /// The person declares that all of it is true.
    pub declares: bool,
}

/// A request that reached the team.
#[derive(SimpleObject)]
pub struct ConfirmedClaim {
    pub number: i64,
    /// Until when the team answers.
    pub due_at: Option<DateTime>,
}

#[derive(Default)]
pub struct CopyrightMutation;

#[Object]
impl CopyrightMutation {
    /// Asks to take a work or chapters down; needs no account. It reaches the
    /// team after the link sent to `email` is used.
    async fn claim_copyright(
        &self,
        ctx: &Context<'_>,
        input: CopyrightClaimInput,
    ) -> GqlResult<bool> {
        let input = app::ClaimInput {
            claimant: input.claimant,
            email: input.email,
            role: input.role.into(),
            holder: input.holder,
            work_slug: input.work_slug,
            chapters: input.chapters,
            proof: input.proof,
            declares: input.declares,
        };
        ctx.app().claim_copyright(ctx.actor(), input).await.gql()?;
        Ok(true)
    }

    /// Uses the link of the e-mail. `null`: it is old or was used.
    async fn confirm_copyright_claim(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 200))] token: String,
    ) -> GqlResult<Option<ConfirmedClaim>> {
        let claim = ctx
            .app()
            .confirm_copyright_claim(ctx.actor(), &token)
            .await
            .gql()?;
        Ok(claim.map(|c| ConfirmedClaim {
            number: c.number,
            due_at: c.due_at,
        }))
    }

    /// Takes the content down (coins used on it go back) or refuses, and
    /// e-mails the answer. Refusing needs a reason. Requires `copyright.manage`.
    async fn decide_copyright_claim(
        &self,
        ctx: &Context<'_>,
        id: ID,
        take_down: bool,
        #[graphql(default, validator(max_length = 4000))] answer: String,
    ) -> GqlResult<ClaimNode> {
        ctx.app()
            .decide_copyright_claim(ctx.actor(), parse_id(&id, "id")?, take_down, &answer)
            .await
            .gql()
            .map(ClaimNode)
    }

    /// Brings the content back as it was, or keeps it down after a contest,
    /// with a reason. Requires `copyright.manage`.
    async fn settle_copyright_claim(
        &self,
        ctx: &Context<'_>,
        id: ID,
        bring_back: bool,
        #[graphql(validator(max_length = 4000))] answer: String,
    ) -> GqlResult<ClaimNode> {
        ctx.app()
            .settle_copyright_claim(ctx.actor(), parse_id(&id, "id")?, bring_back, &answer)
            .await
            .gql()
            .map(ClaimNode)
    }

    /// Requires `copyright.manage`.
    async fn resend_claim_answer(&self, ctx: &Context<'_>, id: ID) -> GqlResult<ClaimNode> {
        ctx.app()
            .resend_claim_answer(ctx.actor(), parse_id(&id, "id")?)
            .await
            .gql()
            .map(ClaimNode)
    }

    /// Who publishes disagrees with a takedown, once. Requires `works.manage`
    /// or `chapters.manage`.
    async fn contest_takedown(
        &self,
        ctx: &Context<'_>,
        id: ID,
        #[graphql(validator(max_length = 4000))] text: String,
    ) -> GqlResult<TakedownNode> {
        ctx.app()
            .contest_takedown(ctx.actor(), parse_id(&id, "id")?, &text)
            .await
            .gql()
            .map(TakedownNode)
    }
}
