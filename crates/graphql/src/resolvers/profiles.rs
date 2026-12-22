use application::PageRequest;
use async_graphql::{Context, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id},
    types::{
        comment::{CommentAuthor, CommentQueueStatus, CommentReasonCount},
        enums::CommentReason,
        pagination::Connection,
        profile::{
            BlockedPerson, ModeratedProfile, MyProfile, PersonInput, ProfileNode, SaveProfileInput,
        },
        reading_list::ListDecision,
    },
};

#[derive(Default)]
pub struct ProfileQuery;

#[Object]
impl ProfileQuery {
    /// `null` when it does not exist, is not public or is not for the viewer.
    async fn profile(&self, ctx: &Context<'_>, id: ID) -> GqlResult<Option<ProfileNode>> {
        let id = parse_id(&id, "id")?;
        let found = ctx.app().profile(ctx.actor(), id).await.gql()?;
        Ok(found.map(|(profile, relation)| ProfileNode { profile, relation }))
    }

    async fn my_profile(&self, ctx: &Context<'_>) -> GqlResult<MyProfile> {
        Ok(ctx.app().my_profile(ctx.actor()).await.gql()?.into())
    }

    /// People the viewer follows, while their pages are public, the latest
    /// followed first.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn my_following(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ProfileNode>> {
        let page = ctx
            .app()
            .my_following(ctx.actor(), PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, |profile| ProfileNode {
            profile,
            relation: application::profiles::Relation {
                following: true,
                ..Default::default()
            },
        }))
    }

    /// People the viewer blocked (at most 500), the latest first.
    async fn my_blocks(&self, ctx: &Context<'_>) -> GqlResult<Vec<BlockedPerson>> {
        let blocks = ctx.app().my_blocks(ctx.actor()).await.gql()?;
        Ok(blocks
            .into_iter()
            .map(|b| BlockedPerson {
                id: id_of(b.id),
                name: b.name,
                created_at: b.created_at,
            })
            .collect())
    }

    /// Pages waiting for approval or reported, the oldest first, or the hidden
    /// ones, the latest first. Requires `comments.moderate`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn profile_queue(
        &self,
        ctx: &Context<'_>,
        #[graphql(default_with = "CommentQueueStatus::Pending")] status: CommentQueueStatus,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ModeratedProfile>> {
        let page = ctx
            .app()
            .profile_queue(
                ctx.actor(),
                status == CommentQueueStatus::Hidden,
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, |(q, reports)| {
            let p = q.profile;
            ModeratedProfile {
                id: id_of(p.id),
                version: p.version,
                hidden: p.hidden_at.is_some(),
                awaits_approval: p.awaits_approval(),
                updated_at: p.updated_at,
                name: p.name.clone(),
                bio: p.bio,
                words: p.words,
                reports: reports
                    .into_iter()
                    .map(|(reason, count)| CommentReasonCount {
                        reason: reason.into(),
                        count,
                    })
                    .collect(),
                author: CommentAuthor {
                    id: id_of(p.user_id),
                    display_name: p.name,
                    username: q.username,
                    suspended: q.suspended,
                },
            }
        }))
    }

    /// Requires `comments.moderate`.
    async fn pending_profile_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        ctx.app().pending_profile_count(ctx.actor()).await.gql()
    }
}

#[derive(Default)]
pub struct ProfileMutation;

#[Object]
impl ProfileMutation {
    /// Saves the viewer's page. Public with banned words in the name or the
    /// bio, it goes to `IN_REVIEW` first. `FORBIDDEN` while suspended.
    async fn save_profile(
        &self,
        ctx: &Context<'_>,
        input: SaveProfileInput,
    ) -> GqlResult<MyProfile> {
        let p = ctx
            .app()
            .save_profile(ctx.actor(), input.into())
            .await
            .gql()?;
        Ok(Some(p).into())
    }

    /// Following brings a notice when the person publishes a list. The person
    /// only knows how many follow them.
    async fn set_following(
        &self,
        ctx: &Context<'_>,
        profile_id: ID,
        following: bool,
    ) -> GqlResult<ProfileNode> {
        let id = parse_id(&profile_id, "profileId")?;
        let (profile, relation) = ctx
            .app()
            .set_following(ctx.actor(), id, following)
            .await
            .gql()?;
        Ok(ProfileNode { profile, relation })
    }

    /// Who is blocked no longer opens the viewer's page, follows them or
    /// answers their comments, and is not told.
    async fn set_blocked(
        &self,
        ctx: &Context<'_>,
        person: PersonInput,
        blocked: bool,
    ) -> GqlResult<bool> {
        ctx.app()
            .set_blocked(ctx.actor(), person.parse()?, blocked)
            .await
            .gql()?;
        Ok(blocked)
    }

    /// Takes back a block of `myBlocks`.
    async fn unblock(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().unblock(ctx.actor(), id).await.gql()?;
        Ok(true)
    }

    /// Asks the moderators to look at the page of someone else.
    async fn report_profile(
        &self,
        ctx: &Context<'_>,
        id: ID,
        reason: CommentReason,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app()
            .report_profile(ctx.actor(), id, reason.into())
            .await
            .gql()?;
        Ok(true)
    }

    /// Decides about a page; `CONFLICT` when its texts changed since
    /// `version`. Requires `comments.moderate`.
    async fn moderate_profile(
        &self,
        ctx: &Context<'_>,
        id: ID,
        version: i32,
        decision: ListDecision,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app()
            .moderate_profile(ctx.actor(), id, version, decision.into())
            .await
            .gql()?;
        Ok(true)
    }
}
