use async_graphql::{Context, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id, parse_ids},
    types::reading_list::ReadingListNode,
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

    /// `null` when it does not exist or is not the viewer's.
    async fn reading_list(&self, ctx: &Context<'_>, id: ID) -> GqlResult<Option<ReadingListNode>> {
        let id = parse_id(&id, "id")?;
        let list = ctx.app().reading_list(ctx.actor(), id).await.gql()?;
        Ok(list.map(ReadingListNode))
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
}
