use application::PageRequest;
use async_graphql::{Context, Object, ID};
use domain::reading_list::ReadingList;

use super::{pagination::Connection, work::WorkNode};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{load_err, ListPreviewKey},
    scalars::{id_of, DateTime},
};

pub struct ReadingListNode(pub ReadingList);

/// A list of works made by a reader. Only its owner sees it.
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
