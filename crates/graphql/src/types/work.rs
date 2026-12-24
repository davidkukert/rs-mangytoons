use async_graphql::{Context, Json, Object, ID};
use domain::catalog::{CreatorRole, TaxonomyKind, Work};

use application::PageRequest;

use super::{
    content::{ChapterNode, ImageNode, VolumeNode},
    enums::{ContentRating, PublicationStatus, ReadingDirection, WorkStatus, WorkType},
    library::WorkViewerStateNode,
    pagination::Connection,
    source::WorkSourceLink,
    term::{CreatorNode, TermNode},
};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{
        load_err, ChapterCountKey, FavoriteCountKey, LatestChapterKey, MediaKey, NextReleaseKey,
        ViewerWorkKey, WorkCreatorsKey, WorkGroupsKey, WorkSourcesKey, WorkTermsKey,
    },
    resolvers::discovery::ScheduledChapterNode,
    scalars::{id_of, DateTime},
};

pub struct WorkNode(pub Work);

impl WorkNode {
    async fn terms(&self, ctx: &Context<'_>, kind: TaxonomyKind) -> GqlResult<Vec<TermNode>> {
        let terms = ctx
            .loaders()
            .catalog
            .load_one(WorkTermsKey(kind, self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or_default();
        Ok(terms.into_iter().map(TermNode).collect())
    }

    async fn creators(&self, ctx: &Context<'_>, role: CreatorRole) -> GqlResult<Vec<CreatorNode>> {
        let list = ctx
            .loaders()
            .catalog
            .load_one(WorkCreatorsKey(role, self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or_default();
        Ok(list.into_iter().map(CreatorNode).collect())
    }
}

/// A manga, manhwa, manhua or similar work.
#[Object(name = "Work")]
impl WorkNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn slug(&self) -> &str {
        &self.0.slug
    }
    async fn title(&self) -> &str {
        &self.0.title
    }
    async fn alt_titles(&self) -> &[String] {
        &self.0.alt_titles
    }
    async fn synopsis(&self) -> &str {
        &self.0.synopsis
    }
    /// The synopsis came in another language and nobody has rewritten it yet.
    async fn synopsis_untranslated(&self) -> bool {
        self.0.synopsis_untranslated
    }
    /// What was written for its link; empty when it is made from the title.
    async fn share_title(&self) -> &str {
        &self.0.share_title
    }
    /// Empty when it is made from the synopsis.
    async fn share_description(&self) -> &str {
        &self.0.share_description
    }
    /// For adults, while those works are off for the whole site: nobody sees
    /// it, even if published.
    async fn off_air(&self) -> bool {
        self.0.off_air
    }
    /// Readers see when its next chapters come out.
    async fn show_schedule(&self) -> bool {
        self.0.show_schedule
    }
    #[graphql(name = "type")]
    async fn work_type(&self) -> WorkType {
        self.0.work_type.into()
    }
    async fn status(&self) -> WorkStatus {
        self.0.status.into()
    }
    async fn publication_status(&self) -> PublicationStatus {
        self.0.publication_status.into()
    }
    async fn original_language(&self) -> &str {
        &self.0.original_language
    }
    async fn origin_country(&self) -> Option<&str> {
        self.0.origin_country.as_deref()
    }
    async fn release_year(&self) -> Option<i32> {
        self.0.release_year
    }
    async fn content_rating(&self) -> ContentRating {
        self.0.content_rating.into()
    }
    async fn reading_direction(&self) -> ReadingDirection {
        self.0.reading_direction.into()
    }
    /// Extra free-form metadata (publisher, links...).
    async fn metadata(&self) -> Json<serde_json::Value> {
        Json(self.0.metadata.clone())
    }
    async fn view_count(&self) -> i64 {
        self.0.view_count
    }
    async fn published_at(&self) -> Option<DateTime> {
        self.0.published_at
    }
    async fn last_chapter_at(&self) -> Option<DateTime> {
        self.0.last_chapter_at
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn updated_at(&self) -> DateTime {
        self.0.updated_at
    }
    async fn deleted_at(&self) -> Option<DateTime> {
        self.0.deleted_at
    }
    async fn genres(&self, ctx: &Context<'_>) -> GqlResult<Vec<TermNode>> {
        self.terms(ctx, TaxonomyKind::Genre).await
    }
    async fn categories(&self, ctx: &Context<'_>) -> GqlResult<Vec<TermNode>> {
        self.terms(ctx, TaxonomyKind::Category).await
    }
    async fn tags(&self, ctx: &Context<'_>) -> GqlResult<Vec<TermNode>> {
        self.terms(ctx, TaxonomyKind::Tag).await
    }
    async fn authors(&self, ctx: &Context<'_>) -> GqlResult<Vec<CreatorNode>> {
        self.creators(ctx, CreatorRole::Author).await
    }
    async fn artists(&self, ctx: &Context<'_>) -> GqlResult<Vec<CreatorNode>> {
        self.creators(ctx, CreatorRole::Artist).await
    }
    /// Cover image with a signed URL.
    async fn cover(&self, ctx: &Context<'_>) -> GqlResult<Option<ImageNode>> {
        let Some(id) = self.0.cover_media_id else {
            return Ok(None);
        };
        let media = ctx
            .loaders()
            .catalog
            .load_one(MediaKey(id))
            .await
            .map_err(load_err)?;
        Ok(media.map(|m| ImageNode::signed(ctx.app(), &m)))
    }
    /// Public catalogs its data came from, to be credited.
    async fn sources(&self, ctx: &Context<'_>) -> GqlResult<Vec<WorkSourceLink>> {
        let list = ctx
            .loaders()
            .catalog
            .load_one(WorkSourcesKey(self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or_default();
        Ok(list.into_iter().map(Into::into).collect())
    }
    /// Who translated its published chapters, from the one with the most.
    async fn groups(&self, ctx: &Context<'_>) -> GqlResult<Vec<super::group::GroupNode>> {
        let list = ctx
            .loaders()
            .catalog
            .load_one(WorkGroupsKey(self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or_default();
        Ok(super::group::visible(ctx, list))
    }
    /// Average reader rating (1 to 10); `null` until there are 5 ratings.
    async fn rating_average(&self) -> Option<f64> {
        domain::rating::public_average(self.0.rating_sum, self.0.rating_count)
    }
    async fn rating_count(&self) -> i64 {
        self.0.rating_count
    }
    /// Number of users who favorited the work.
    async fn favorite_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        Ok(ctx
            .loaders()
            .catalog
            .load_one(FavoriteCountKey(self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or(0))
    }
    /// The signed-in user's library/favorite/progress state (`null` when anonymous).
    async fn viewer(&self, ctx: &Context<'_>) -> GqlResult<Option<WorkViewerStateNode>> {
        let Some(loader) = &ctx.loaders().viewer else {
            return Ok(None);
        };
        let state = loader
            .load_one(ViewerWorkKey(self.0.id))
            .await
            .map_err(load_err)?;
        Ok(Some(WorkViewerStateNode(state.unwrap_or_default())))
    }
    /// Number of published chapters.
    async fn chapter_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        Ok(ctx
            .loaders()
            .catalog
            .load_one(ChapterCountKey(self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or(0))
    }
    /// Most recent published chapter in reading order.
    async fn latest_chapter(&self, ctx: &Context<'_>) -> GqlResult<Option<ChapterNode>> {
        Ok(ctx
            .loaders()
            .catalog
            .load_one(LatestChapterKey(self.0.id))
            .await
            .map_err(load_err)?
            .map(ChapterNode))
    }
    /// The next one to come out, when the work shows it.
    async fn next_release(&self, ctx: &Context<'_>) -> GqlResult<Option<ScheduledChapterNode>> {
        if !self.0.show_schedule {
            return Ok(None);
        }
        Ok(ctx
            .loaders()
            .catalog
            .load_one(NextReleaseKey(self.0.id))
            .await
            .map_err(load_err)?
            .map(ScheduledChapterNode))
    }
    async fn volumes(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = false)] include_deleted: bool,
    ) -> GqlResult<Vec<VolumeNode>> {
        let list = ctx
            .app()
            .list_volumes(ctx.actor(), self.0.id, include_deleted)
            .await
            .gql()?;
        Ok(list.into_iter().map(VolumeNode).collect())
    }
    /// Chapters in reading order (`descending` for newest first). Drafts and
    /// deleted chapters (`includeHidden`) require `chapters.manage`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn chapters(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        #[graphql(default = false)] descending: bool,
        #[graphql(default = false)] include_hidden: bool,
    ) -> GqlResult<Connection<ChapterNode>> {
        let page = ctx
            .app()
            .list_chapters(
                ctx.actor(),
                self.0.id,
                include_hidden,
                descending,
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, ChapterNode))
    }
}
