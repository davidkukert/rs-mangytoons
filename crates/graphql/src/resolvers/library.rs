use application::{library::ProgressInput, PageRequest};
use async_graphql::{Context, InputObject, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{parse_id, DateTime},
    types::{
        enums::{LibrarySort, LibraryStatus},
        library::{
            FavoriteNode, HistoryEntryNode, LibraryEntryNode, ProgressPayload, ReadingProgressNode,
            ReadingStatsNode,
        },
        pagination::Connection,
        work::WorkNode,
    },
};

#[derive(Default)]
pub struct LibraryQuery;

/// All `my*` fields read the signed-in user's own data and require
/// authentication (`UNAUTHENTICATED` otherwise).
#[Object]
impl LibraryQuery {
    /// Library entries (most recently changed first by default).
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn my_library(
        &self,
        ctx: &Context<'_>,
        status: Option<LibraryStatus>,
        #[graphql(default)] sort: LibrarySort,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<LibraryEntryNode>> {
        let page = ctx
            .app()
            .my_library(
                ctx.actor(),
                status.map(Into::into),
                sort.into(),
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, LibraryEntryNode))
    }

    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn my_favorites(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<FavoriteNode>> {
        let page = ctx
            .app()
            .my_favorites(ctx.actor(), PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, FavoriteNode))
    }

    /// Chapters read, most recent first (optionally of one work).
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn my_reading_history(
        &self,
        ctx: &Context<'_>,
        work_id: Option<ID>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<HistoryEntryNode>> {
        let work_id = work_id.map(|id| parse_id(&id, "workId")).transpose()?;
        let page = ctx
            .app()
            .my_history(ctx.actor(), work_id, PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, HistoryEntryNode))
    }

    /// Works in progress, most recently read first.
    #[graphql(complexity = "limit.clamp(1, 50) as usize * child_complexity")]
    async fn continue_reading(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 10)] limit: i32,
    ) -> GqlResult<Vec<ReadingProgressNode>> {
        let list = ctx.app().continue_reading(ctx.actor(), limit).await.gql()?;
        Ok(list.into_iter().map(ReadingProgressNode).collect())
    }

    async fn my_reading_stats(&self, ctx: &Context<'_>) -> GqlResult<ReadingStatsNode> {
        Ok(ctx.app().reading_stats(ctx.actor()).await.gql()?.into())
    }

    /// Suggestions based on the genres/tags the user reads; popular works
    /// for anonymous users. Kept for older apps: use `recommendations`.
    #[graphql(complexity = "limit.clamp(1, 50) as usize * child_complexity")]
    async fn recommended_works(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 12)] limit: i32,
    ) -> GqlResult<Vec<WorkNode>> {
        let list = ctx
            .app()
            .recommended_works(ctx.actor(), limit)
            .await
            .gql()?;
        Ok(list.into_iter().map(WorkNode).collect())
    }
}

#[derive(InputObject)]
pub struct ReadingProgressInput {
    pub chapter_id: ID,
    /// 1-based page within the chapter.
    pub page_number: i32,
    #[graphql(default = false)]
    pub completed: bool,
    /// When the position changed on the device. The most recent update wins;
    /// resending the same update is harmless.
    pub client_updated_at: DateTime,
    /// Optional identifier of the device/browser (max 64 characters).
    #[graphql(validator(max_length = 64))]
    pub device_id: Option<String>,
}

#[derive(Default)]
pub struct LibraryMutation;

#[Object]
impl LibraryMutation {
    /// Adds the work to the library or changes its status (idempotent).
    async fn set_library_status(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        #[graphql(default_with = "LibraryStatus::Reading")] status: LibraryStatus,
    ) -> GqlResult<LibraryEntryNode> {
        let wid = parse_id(&work_id, "workId")?;
        Ok(LibraryEntryNode(
            ctx.app()
                .set_library_status(ctx.actor(), wid, status.into())
                .await
                .gql()?,
        ))
    }

    /// Returns whether an entry was removed (idempotent).
    async fn remove_from_library(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<bool> {
        ctx.app()
            .remove_from_library(ctx.actor(), parse_id(&work_id, "workId")?)
            .await
            .gql()
    }

    /// Idempotent.
    async fn add_favorite(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<FavoriteNode> {
        Ok(FavoriteNode(
            ctx.app()
                .add_favorite(ctx.actor(), parse_id(&work_id, "workId")?)
                .await
                .gql()?,
        ))
    }

    /// Returns whether a favorite was removed (idempotent).
    async fn remove_favorite(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<bool> {
        ctx.app()
            .remove_favorite(ctx.actor(), parse_id(&work_id, "workId")?)
            .await
            .gql()
    }

    /// Saves the reading position and records history. Idempotent and safe
    /// for concurrent devices (last `clientUpdatedAt` wins).
    async fn update_reading_progress(
        &self,
        ctx: &Context<'_>,
        input: ReadingProgressInput,
    ) -> GqlResult<ProgressPayload> {
        let input = ProgressInput {
            chapter_id: parse_id(&input.chapter_id, "chapterId")?,
            page_number: input.page_number,
            completed: input.completed,
            client_updated_at: input.client_updated_at,
            device_id: input.device_id,
        };
        let out = ctx
            .app()
            .update_reading_progress(ctx.actor(), input)
            .await
            .gql()?;
        Ok(ProgressPayload {
            progress: ReadingProgressNode(out.progress),
            applied: out.applied,
        })
    }

    /// Forgets progress and history of a work.
    async fn reset_reading_progress(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<bool> {
        ctx.app()
            .reset_progress(ctx.actor(), parse_id(&work_id, "workId")?)
            .await
            .gql()
    }

    /// Clears history (of one work, or all). Returns how many entries were removed.
    async fn clear_reading_history(
        &self,
        ctx: &Context<'_>,
        work_id: Option<ID>,
    ) -> GqlResult<i64> {
        let wid = work_id.map(|id| parse_id(&id, "workId")).transpose()?;
        Ok(ctx.app().clear_history(ctx.actor(), wid).await.gql()? as i64)
    }
}
