use application::PageRequest;
use async_graphql::{Context, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id, parse_ids},
    types::{
        comment::{CommentAuthor, CommentQueueStatus, CommentReasonCount},
        enums::CommentReason,
        pagination::Connection,
        reading_list::{ListDecision, ModeratedList, PublicListSort, ReadingListNode},
    },
};

#[derive(Default)]
pub struct ReadingListQuery;

#[Object]
impl ReadingListQuery {
    /// The viewer's lists (at most 50), the most recently changed first.
    async fn my_lists(&self, ctx: &Context<'_>) -> GqlResult<Vec<ReadingListNode>> {
        let lists = ctx.app().my_lists(ctx.actor()).await.gql()?;
        Ok(lists.into_iter().map(ReadingListNode).collect())
    }

    /// Ids of the viewer's lists that have the work.
    async fn my_lists_with(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<Vec<ID>> {
        let work = parse_id(&work_id, "workId")?;
        let ids = ctx.app().my_lists_with(ctx.actor(), work).await.gql()?;
        Ok(ids.into_iter().map(id_of).collect())
    }

    /// `null` when it does not exist or is not public.
    async fn reading_list(&self, ctx: &Context<'_>, id: ID) -> GqlResult<Option<ReadingListNode>> {
        let id = parse_id(&id, "id")?;
        let list = ctx.app().reading_list(ctx.actor(), id).await.gql()?;
        Ok(list.map(ReadingListNode))
    }

    /// Public lists of every reader, while they have something to read.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn public_lists(
        &self,
        ctx: &Context<'_>,
        #[graphql(desc = "Part of the name.", validator(max_length = 80))] search: Option<String>,
        #[graphql(desc = "Only the ones that have this work.")] work_id: Option<ID>,
        #[graphql(default_with = "PublicListSort::Recent")] sort: PublicListSort,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ReadingListNode>> {
        let work = work_id.map(|w| parse_id(&w, "workId")).transpose()?;
        let page = ctx
            .app()
            .public_lists(
                search.as_deref(),
                work,
                sort == PublicListSort::MostLiked,
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, ReadingListNode))
    }

    /// Lists of others the viewer liked, the latest liked first.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn my_liked_lists(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ReadingListNode>> {
        let page = ctx
            .app()
            .my_liked_lists(ctx.actor(), PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, ReadingListNode))
    }

    /// Whether readers can make their lists public.
    async fn public_lists_enabled(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app().public_lists_enabled().await.gql()
    }

    /// Lists waiting for approval or reported, the oldest first, or the hidden
    /// ones, the latest first. Requires `comments.moderate`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn list_queue(
        &self,
        ctx: &Context<'_>,
        #[graphql(default_with = "CommentQueueStatus::Pending")] status: CommentQueueStatus,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ModeratedList>> {
        let page = ctx
            .app()
            .list_queue(
                ctx.actor(),
                status == CommentQueueStatus::Hidden,
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, |(q, reports)| {
            let l = q.list;
            ModeratedList {
                id: id_of(l.id),
                version: l.version,
                hidden: l.hidden_at.is_some(),
                awaits_approval: l.awaits_approval(),
                updated_at: l.updated_at,
                title: l.title,
                description: l.description,
                words: l.words,
                reports: reports
                    .into_iter()
                    .map(|(reason, count)| CommentReasonCount {
                        reason: reason.into(),
                        count,
                    })
                    .collect(),
                author: CommentAuthor {
                    id: id_of(l.user_id),
                    display_name: q.display_name,
                    username: q.username,
                    suspended: q.suspended,
                },
            }
        }))
    }

    /// Requires `comments.moderate`.
    async fn pending_list_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        ctx.app().pending_list_count(ctx.actor()).await.gql()
    }
}

#[derive(Default)]
pub struct ReadingListMutation;

#[Object]
impl ReadingListMutation {
    /// Creates a list or, with `id`, changes its texts.
    async fn save_list(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        title: String,
        #[graphql(default)] description: String,
    ) -> GqlResult<ReadingListNode> {
        let id = id.map(|i| parse_id(&i, "id")).transpose()?;
        let list = ctx
            .app()
            .save_list(ctx.actor(), id, &title, &description)
            .await
            .gql()?;
        Ok(ReadingListNode(list))
    }

    async fn delete_list(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().delete_list(ctx.actor(), id).await.gql()?;
        Ok(true)
    }

    /// Adds the work at the end of the list or takes it out (up to 200).
    async fn set_work_in_list(
        &self,
        ctx: &Context<'_>,
        list_id: ID,
        work_id: ID,
        present: bool,
    ) -> GqlResult<ReadingListNode> {
        let list = parse_id(&list_id, "listId")?;
        let work = parse_id(&work_id, "workId")?;
        let list = ctx
            .app()
            .set_work_in_list(ctx.actor(), list, work, present)
            .await
            .gql()?;
        Ok(ReadingListNode(list))
    }

    /// The given works come first, in this order; any other stays after them.
    async fn reorder_list(
        &self,
        ctx: &Context<'_>,
        id: ID,
        work_ids: Vec<ID>,
    ) -> GqlResult<ReadingListNode> {
        let id = parse_id(&id, "id")?;
        let works = parse_ids(Some(&work_ids), "workIds")?;
        let list = ctx
            .app()
            .reorder_list(ctx.actor(), id, &works)
            .await
            .gql()?;
        Ok(ReadingListNode(list))
    }

    /// Publishes the list or makes it private. With banned words in its name
    /// or description it goes to `IN_REVIEW` first. Fails with `FORBIDDEN`
    /// while the viewer is suspended and `CONFLICT` where public lists are off.
    async fn set_list_public(
        &self,
        ctx: &Context<'_>,
        id: ID,
        public: bool,
    ) -> GqlResult<ReadingListNode> {
        let id = parse_id(&id, "id")?;
        let list = ctx
            .app()
            .set_list_public(ctx.actor(), id, public)
            .await
            .gql()?;
        Ok(ReadingListNode(list))
    }

    /// Likes a list of someone else or takes the like back.
    async fn set_list_liked(
        &self,
        ctx: &Context<'_>,
        id: ID,
        liked: bool,
    ) -> GqlResult<ReadingListNode> {
        let id = parse_id(&id, "id")?;
        let list = ctx
            .app()
            .set_list_liked(ctx.actor(), id, liked)
            .await
            .gql()?;
        Ok(ReadingListNode(list))
    }

    /// Asks the moderators to look at a list of someone else.
    async fn report_list(
        &self,
        ctx: &Context<'_>,
        id: ID,
        reason: CommentReason,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app()
            .report_list(ctx.actor(), id, reason.into())
            .await
            .gql()?;
        Ok(true)
    }

    /// Decides about a list; `CONFLICT` when its texts changed since
    /// `version`. Requires `comments.moderate`.
    async fn moderate_list(
        &self,
        ctx: &Context<'_>,
        id: ID,
        version: i32,
        decision: ListDecision,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app()
            .moderate_list(ctx.actor(), id, version, decision.into())
            .await
            .gql()?;
        Ok(true)
    }

    /// Turns public lists on or off in the whole site. Requires
    /// `comments.moderate`.
    async fn set_public_lists_enabled(&self, ctx: &Context<'_>, enabled: bool) -> GqlResult<bool> {
        ctx.app()
            .set_public_lists_enabled(ctx.actor(), enabled)
            .await
            .gql()?;
        Ok(enabled)
    }
}
