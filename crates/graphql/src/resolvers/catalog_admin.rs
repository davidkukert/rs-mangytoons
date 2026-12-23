use application::catalog_admin::{BulkWorkAction as AppBulk, NamedInput, WorkInput};
use async_graphql::{Context, Enum, InputObject, Json, MaybeUndefined, Object, SimpleObject, ID};
use domain::catalog::PublicationStatus as DomainPublication;

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id, parse_ids},
    types::{
        enums::{ContentRating, ReadingDirection, TaxonomyKind, WorkStatus, WorkType},
        source::WorkSourceInput,
        term::{CreatorNode, TermNode},
        work::WorkNode,
    },
};

#[derive(InputObject)]
pub struct CreateWorkInput {
    #[graphql(validator(max_length = 300))]
    pub title: String,
    #[graphql(name = "type")]
    pub work_type: WorkType,
    /// Generated from the title when omitted.
    #[graphql(validator(max_length = 120))]
    pub slug: Option<String>,
    #[graphql(validator(max_items = 20))]
    pub alt_titles: Option<Vec<String>>,
    #[graphql(validator(max_length = 10000))]
    pub synopsis: Option<String>,
    /// The synopsis is still in another language. When omitted, writing another
    /// one clears it.
    pub synopsis_untranslated: Option<bool>,
    /// How its link looks in search engines and messages. Empty: the title.
    #[graphql(validator(max_length = 100))]
    pub share_title: Option<String>,
    /// Empty: the start of the synopsis.
    #[graphql(validator(max_length = 200))]
    pub share_description: Option<String>,
    /// Readers see when its next chapters come out. Starts off.
    pub show_schedule: Option<bool>,
    pub status: Option<WorkStatus>,
    #[graphql(validator(max_length = 16))]
    pub original_language: Option<String>,
    #[graphql(validator(max_length = 2))]
    pub origin_country: Option<String>,
    pub release_year: Option<i32>,
    pub content_rating: Option<ContentRating>,
    pub reading_direction: Option<ReadingDirection>,
    pub metadata: Option<Json<serde_json::Value>>,
    #[graphql(validator(max_items = 30))]
    pub genre_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 30))]
    pub category_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 30))]
    pub tag_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 30))]
    pub author_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 30))]
    pub artist_ids: Option<Vec<ID>>,
    /// Where the data came from, if imported.
    pub source: Option<WorkSourceInput>,
}

/// Partial update: omitted fields keep their value; `null` clears
/// `originCountry`/`releaseYear`; relation lists replace the current ones.
#[derive(InputObject)]
pub struct UpdateWorkInput {
    #[graphql(validator(max_length = 300))]
    pub title: Option<String>,
    #[graphql(name = "type")]
    pub work_type: Option<WorkType>,
    #[graphql(validator(max_length = 120))]
    pub slug: Option<String>,
    #[graphql(validator(max_items = 20))]
    pub alt_titles: Option<Vec<String>>,
    #[graphql(validator(max_length = 10000))]
    pub synopsis: Option<String>,
    /// The synopsis is still in another language. When omitted, writing another
    /// one clears it.
    pub synopsis_untranslated: Option<bool>,
    /// How its link looks in search engines and messages. Empty: the title.
    #[graphql(validator(max_length = 100))]
    pub share_title: Option<String>,
    /// Empty: the start of the synopsis.
    #[graphql(validator(max_length = 200))]
    pub share_description: Option<String>,
    /// Readers see when its next chapters come out. Starts off.
    pub show_schedule: Option<bool>,
    pub status: Option<WorkStatus>,
    #[graphql(validator(max_length = 16))]
    pub original_language: Option<String>,
    pub origin_country: MaybeUndefined<String>,
    pub release_year: MaybeUndefined<i32>,
    pub content_rating: Option<ContentRating>,
    pub reading_direction: Option<ReadingDirection>,
    pub metadata: Option<Json<serde_json::Value>>,
    #[graphql(validator(max_items = 30))]
    pub genre_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 30))]
    pub category_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 30))]
    pub tag_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 30))]
    pub author_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 30))]
    pub artist_ids: Option<Vec<ID>>,
}

fn opt_ids(ids: Option<Vec<ID>>, field: &str) -> GqlResult<Option<Vec<uuid::Uuid>>> {
    ids.map(|v| parse_ids(Some(&v), field)).transpose()
}

fn maybe<T>(v: MaybeUndefined<T>) -> Option<Option<T>> {
    match v {
        MaybeUndefined::Undefined => None,
        MaybeUndefined::Null => Some(None),
        MaybeUndefined::Value(v) => Some(Some(v)),
    }
}

impl CreateWorkInput {
    fn into_input(self) -> GqlResult<WorkInput> {
        Ok(WorkInput {
            slug: self.slug,
            title: Some(self.title),
            alt_titles: self.alt_titles,
            synopsis: self.synopsis,
            synopsis_untranslated: self.synopsis_untranslated,
            share_title: self.share_title,
            share_description: self.share_description,
            show_schedule: self.show_schedule,
            work_type: Some(self.work_type.into()),
            status: self.status.map(Into::into),
            original_language: self.original_language,
            origin_country: self.origin_country.map(Some),
            release_year: self.release_year.map(Some),
            content_rating: self.content_rating.map(Into::into),
            reading_direction: self.reading_direction.map(Into::into),
            metadata: self.metadata.map(|j| j.0),
            genre_ids: opt_ids(self.genre_ids, "genreIds")?,
            category_ids: opt_ids(self.category_ids, "categoryIds")?,
            tag_ids: opt_ids(self.tag_ids, "tagIds")?,
            author_ids: opt_ids(self.author_ids, "authorIds")?,
            artist_ids: opt_ids(self.artist_ids, "artistIds")?,
            source: self.source.map(|s| (s.source.into(), s.external_id)),
        })
    }
}

impl UpdateWorkInput {
    fn into_input(self) -> GqlResult<WorkInput> {
        Ok(WorkInput {
            slug: self.slug,
            title: self.title,
            alt_titles: self.alt_titles,
            synopsis: self.synopsis,
            synopsis_untranslated: self.synopsis_untranslated,
            share_title: self.share_title,
            share_description: self.share_description,
            show_schedule: self.show_schedule,
            work_type: self.work_type.map(Into::into),
            status: self.status.map(Into::into),
            original_language: self.original_language,
            origin_country: maybe(self.origin_country),
            release_year: maybe(self.release_year),
            content_rating: self.content_rating.map(Into::into),
            reading_direction: self.reading_direction.map(Into::into),
            metadata: self.metadata.map(|j| j.0),
            genre_ids: opt_ids(self.genre_ids, "genreIds")?,
            category_ids: opt_ids(self.category_ids, "categoryIds")?,
            tag_ids: opt_ids(self.tag_ids, "tagIds")?,
            author_ids: opt_ids(self.author_ids, "authorIds")?,
            artist_ids: opt_ids(self.artist_ids, "artistIds")?,
            source: None,
        })
    }
}

#[derive(InputObject)]
pub struct TermInput {
    #[graphql(validator(max_length = 80))]
    pub name: Option<String>,
    #[graphql(validator(max_length = 120))]
    pub slug: Option<String>,
    #[graphql(validator(max_length = 1000))]
    pub description: Option<String>,
}

#[derive(InputObject)]
pub struct CreatorInput {
    #[graphql(validator(max_length = 200))]
    pub name: Option<String>,
    #[graphql(validator(max_length = 120))]
    pub slug: Option<String>,
    #[graphql(validator(max_items = 20))]
    pub alt_names: Option<Vec<String>>,
    #[graphql(validator(max_length = 5000))]
    pub bio: Option<String>,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum BulkWorkAction {
    Publish,
    Unpublish,
    Archive,
    Delete,
    Restore,
}

#[derive(SimpleObject)]
pub struct BulkFailure {
    pub id: ID,
    pub code: String,
    pub message: String,
}

#[derive(SimpleObject)]
pub struct BulkResult {
    pub succeeded: Vec<ID>,
    pub failed: Vec<BulkFailure>,
}

#[derive(Default)]
pub struct CatalogAdminMutation;

#[Object]
impl CatalogAdminMutation {
    /// Creates a draft work. Requires `works.manage`.
    async fn create_work(&self, ctx: &Context<'_>, input: CreateWorkInput) -> GqlResult<WorkNode> {
        Ok(WorkNode(
            ctx.app()
                .create_work(ctx.actor(), input.into_input()?)
                .await
                .gql()?,
        ))
    }

    async fn update_work(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: UpdateWorkInput,
    ) -> GqlResult<WorkNode> {
        let w = ctx
            .app()
            .update_work(ctx.actor(), parse_id(&id, "id")?, input.into_input()?)
            .await
            .gql()?;
        Ok(WorkNode(w))
    }

    /// Requires `works.publish`.
    async fn publish_work(&self, ctx: &Context<'_>, id: ID) -> GqlResult<WorkNode> {
        publication(ctx, id, DomainPublication::Published).await
    }

    /// Moves a work back to draft. Requires `works.publish`.
    async fn unpublish_work(&self, ctx: &Context<'_>, id: ID) -> GqlResult<WorkNode> {
        publication(ctx, id, DomainPublication::Draft).await
    }

    /// Hides a work from the public catalog while keeping it intact.
    async fn archive_work(&self, ctx: &Context<'_>, id: ID) -> GqlResult<WorkNode> {
        publication(ctx, id, DomainPublication::Archived).await
    }

    /// Moves a work to the trash (soft delete).
    async fn delete_work(&self, ctx: &Context<'_>, id: ID) -> GqlResult<WorkNode> {
        Ok(WorkNode(
            ctx.app()
                .set_work_deleted(ctx.actor(), parse_id(&id, "id")?, true)
                .await
                .gql()?,
        ))
    }

    /// Restores a work from the trash.
    async fn restore_work(&self, ctx: &Context<'_>, id: ID) -> GqlResult<WorkNode> {
        Ok(WorkNode(
            ctx.app()
                .set_work_deleted(ctx.actor(), parse_id(&id, "id")?, false)
                .await
                .gql()?,
        ))
    }

    /// Irreversibly removes a work that is in the trash. Requires `content.purge`.
    async fn purge_work(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        ctx.app()
            .purge_work(ctx.actor(), parse_id(&id, "id")?)
            .await
            .gql()
    }

    /// Applies an action to up to 100 works; each item is audited.
    async fn bulk_work_action(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_items = 100))] ids: Vec<ID>,
        action: BulkWorkAction,
    ) -> GqlResult<BulkResult> {
        let ids = parse_ids(Some(&ids), "ids")?;
        let action = match action {
            BulkWorkAction::Publish => AppBulk::Publish,
            BulkWorkAction::Unpublish => AppBulk::Unpublish,
            BulkWorkAction::Archive => AppBulk::Archive,
            BulkWorkAction::Delete => AppBulk::Delete,
            BulkWorkAction::Restore => AppBulk::Restore,
        };
        let r = ctx
            .app()
            .bulk_work_action(ctx.actor(), &ids, action)
            .await
            .gql()?;
        Ok(BulkResult {
            succeeded: r.succeeded.into_iter().map(id_of).collect(),
            failed: r
                .failed
                .into_iter()
                .map(|f| BulkFailure {
                    id: id_of(f.id),
                    code: f.code.into(),
                    message: f.message,
                })
                .collect(),
        })
    }

    /// Creates a genre, category or tag. Requires `taxonomy.manage`.
    async fn create_term(
        &self,
        ctx: &Context<'_>,
        kind: TaxonomyKind,
        input: TermInput,
    ) -> GqlResult<TermNode> {
        let input = NamedInput {
            slug: input.slug,
            name: input.name,
            description: input.description,
            alt_names: None,
        };
        Ok(TermNode(
            ctx.app()
                .save_term(ctx.actor(), kind.into(), None, input)
                .await
                .gql()?,
        ))
    }

    async fn update_term(
        &self,
        ctx: &Context<'_>,
        kind: TaxonomyKind,
        id: ID,
        input: TermInput,
    ) -> GqlResult<TermNode> {
        let input = NamedInput {
            slug: input.slug,
            name: input.name,
            description: input.description,
            alt_names: None,
        };
        let id = parse_id(&id, "id")?;
        Ok(TermNode(
            ctx.app()
                .save_term(ctx.actor(), kind.into(), Some(id), input)
                .await
                .gql()?,
        ))
    }

    async fn delete_term(
        &self,
        ctx: &Context<'_>,
        kind: TaxonomyKind,
        id: ID,
    ) -> GqlResult<TermNode> {
        let t = ctx
            .app()
            .set_term_deleted(ctx.actor(), kind.into(), parse_id(&id, "id")?, true)
            .await
            .gql()?;
        Ok(TermNode(t))
    }

    async fn restore_term(
        &self,
        ctx: &Context<'_>,
        kind: TaxonomyKind,
        id: ID,
    ) -> GqlResult<TermNode> {
        let t = ctx
            .app()
            .set_term_deleted(ctx.actor(), kind.into(), parse_id(&id, "id")?, false)
            .await
            .gql()?;
        Ok(TermNode(t))
    }

    /// Creates an author/artist. Requires `taxonomy.manage`.
    async fn create_creator(
        &self,
        ctx: &Context<'_>,
        input: CreatorInput,
    ) -> GqlResult<CreatorNode> {
        let input = NamedInput {
            slug: input.slug,
            name: input.name,
            description: input.bio,
            alt_names: input.alt_names,
        };
        Ok(CreatorNode(
            ctx.app()
                .save_creator(ctx.actor(), None, input)
                .await
                .gql()?,
        ))
    }

    async fn update_creator(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: CreatorInput,
    ) -> GqlResult<CreatorNode> {
        let input = NamedInput {
            slug: input.slug,
            name: input.name,
            description: input.bio,
            alt_names: input.alt_names,
        };
        let id = parse_id(&id, "id")?;
        Ok(CreatorNode(
            ctx.app()
                .save_creator(ctx.actor(), Some(id), input)
                .await
                .gql()?,
        ))
    }

    async fn delete_creator(&self, ctx: &Context<'_>, id: ID) -> GqlResult<CreatorNode> {
        Ok(CreatorNode(
            ctx.app()
                .set_creator_deleted(ctx.actor(), parse_id(&id, "id")?, true)
                .await
                .gql()?,
        ))
    }

    async fn restore_creator(&self, ctx: &Context<'_>, id: ID) -> GqlResult<CreatorNode> {
        Ok(CreatorNode(
            ctx.app()
                .set_creator_deleted(ctx.actor(), parse_id(&id, "id")?, false)
                .await
                .gql()?,
        ))
    }
}

async fn publication(ctx: &Context<'_>, id: ID, status: DomainPublication) -> GqlResult<WorkNode> {
    let w = ctx
        .app()
        .set_work_publication(ctx.actor(), parse_id(&id, "id")?, status)
        .await
        .gql()?;
    Ok(WorkNode(w))
}
