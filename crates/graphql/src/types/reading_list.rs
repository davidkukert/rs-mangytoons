use application::PageRequest;
use async_graphql::{Context, Enum, Object, SimpleObject, ID};
use domain::reading_list::ReadingList;

use super::{
    comment::{CommentAuthor, CommentReasonCount},
    pagination::Connection,
    profile::open_profile,
    work::WorkNode,
};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{load_err, ListPreviewKey, UserKey},
    scalars::{id_of, DateTime},
};

pub struct ReadingListNode(pub ReadingList);

/// A list of works made by a reader.
#[Object(name = "ReadingList")]
impl ReadingListNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn title(&self) -> &str {
        &self.0.title
    }
    async fn description(&self) -> &str {
        &self.0.description
    }
    async fn updated_at(&self) -> DateTime {
        self.0.updated_at
    }
    /// Display name of who made it.
    async fn owner(&self, ctx: &Context<'_>) -> GqlResult<Option<String>> {
        let user = ctx
            .loaders()
            .users
            .load_one(UserKey(self.0.user_id))
            .await
            .map_err(load_err)?;
        Ok(user.map(|u| u.display_name))
    }
    /// Page of who made it, while it is public.
    async fn owner_profile_id(&self, ctx: &Context<'_>) -> GqlResult<Option<ID>> {
        open_profile(ctx, self.0.user_id).await
    }
    /// Made by the viewer.
    #[graphql(name = "mine")]
    async fn is_mine(&self, ctx: &Context<'_>) -> bool {
        ctx.actor().user_id == Some(self.0.user_id)
    }
    /// Only for its owner; `null` for the others.
    async fn state(&self, ctx: &Context<'_>) -> Option<ReadingListState> {
        (ctx.actor().user_id == Some(self.0.user_id)).then(|| self.0.state().into())
    }
    /// The viewer can add, remove and order its works.
    async fn can_edit(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app().can_edit_list(ctx.actor(), &self.0).await.gql()
    }
    /// Who else edits the works, for the people in the list; `null` for the
    /// others.
    async fn members(&self, ctx: &Context<'_>) -> GqlResult<Option<Vec<ListMember>>> {
        let me = ctx.actor().user_id;
        let members = ctx.app().list_members(ctx.actor(), &self.0).await.gql()?;
        Ok(members.map(|list| {
            list.into_iter()
                .map(|m| ListMember {
                    id: id_of(m.id),
                    name: m.name,
                    me: me == Some(m.user_id),
                })
                .collect()
        }))
    }
    /// When the invitation link expires, for the owner while there is one.
    async fn invite_expires_at(&self, ctx: &Context<'_>) -> GqlResult<Option<DateTime>> {
        ctx.app()
            .list_invite_expiry(ctx.actor(), &self.0)
            .await
            .gql()
    }
    /// The owner wants comments while it is public; see also `commentSpace`.
    async fn comments_enabled(&self) -> bool {
        self.0.comments_enabled
    }
    async fn like_count(&self) -> i32 {
        self.0.like_count
    }
    /// The viewer liked it.
    async fn liked(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app().list_liked(ctx.actor(), self.0.id).await.gql()
    }
    /// The viewer already reported it as it is now.
    async fn reported(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app().list_reported(ctx.actor(), &self.0).await.gql()
    }
    /// Works readers can open now.
    async fn work_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        Ok(self.preview(ctx).await?.0)
    }
    /// The first four works, for a cover.
    #[graphql(complexity = "4 * child_complexity")]
    async fn previews(&self, ctx: &Context<'_>) -> GqlResult<Vec<WorkNode>> {
        Ok(self
            .preview(ctx)
            .await?
            .1
            .into_iter()
            .map(WorkNode)
            .collect())
    }
    /// Works in the chosen order.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn works(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<WorkNode>> {
        let page = ctx
            .app()
            .works_of_list(self.0.id, PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, WorkNode))
    }
}

impl ReadingListNode {
    async fn preview(&self, ctx: &Context<'_>) -> GqlResult<(i64, Vec<domain::catalog::Work>)> {
        Ok(ctx
            .loaders()
            .catalog
            .load_one(ListPreviewKey(self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or_default())
    }
}

/// Someone who edits the works of a list with its owner.
#[derive(SimpleObject)]
pub struct ListMember {
    /// Of the participation; see `removeListMember`.
    pub id: ID,
    pub name: String,
    /// It is the viewer.
    pub me: bool,
}

/// A new link, only shown this once.
#[derive(SimpleObject)]
pub struct ListInviteLink {
    pub token: String,
    pub expires_at: DateTime,
}

/// What an invitation is for.
#[derive(SimpleObject)]
pub struct ListInvitation {
    pub list_id: ID,
    pub title: String,
    /// Display name of who made the list.
    pub owner: Option<String>,
    /// The viewer already edits it.
    pub joined: bool,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum PublicListSort {
    /// Latest published first.
    Recent,
    MostLiked,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::reading_list::ListState")]
pub enum ReadingListState {
    Private,
    Public,
    /// Waits for a moderator; only its owner sees it.
    InReview,
    /// Not approved: private again. It can be changed and published.
    Refused,
    /// Taken down by a moderator.
    Hidden,
}

/// Decision about a list.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::reading_list::ListDecision")]
pub enum ListDecision {
    /// Published, or kept when it was only reported.
    Approve,
    /// Private again; only while it waits for approval.
    Refuse,
    /// Out of sight; can be restored.
    Hide,
    Restore,
}

/// A list as moderators see it.
#[derive(SimpleObject)]
pub struct ModeratedList {
    pub id: ID,
    /// Send it back with the decision.
    pub version: i32,
    pub title: String,
    pub description: String,
    pub hidden: bool,
    /// Not public until someone approves it.
    pub awaits_approval: bool,
    pub updated_at: DateTime,
    /// Banned words found in the texts.
    pub words: Vec<String>,
    /// Open reports, by reason.
    pub reports: Vec<CommentReasonCount>,
    pub author: CommentAuthor,
}
