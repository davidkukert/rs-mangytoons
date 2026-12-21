use async_graphql::{Context, Json, Object, ID};
use domain::catalog::{CreatorRole, TaxonomyKind, Work};

use super::{
    enums::{ContentRating, PublicationStatus, ReadingDirection, WorkStatus, WorkType},
    term::{CreatorNode, TermNode},
};
use crate::{
    context::CtxExt,
    error::GqlResult,
    loaders::{load_err, WorkCreatorsKey, WorkTermsKey},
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
}
