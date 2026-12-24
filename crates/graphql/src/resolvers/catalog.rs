use application::{catalog::WorkFilter, PageRequest};
use async_graphql::{Context, InputObject, Object, ID};
use domain::catalog::TaxonomyKind as DomainTaxonomyKind;

use crate::{
    context::CtxExt,
    error::{invalid, GqlResult, ResultExt},
    scalars::{parse_id, parse_ids},
    types::{
        enums::{PublicationStatus, WorkSort, WorkStatus, WorkType},
        pagination::Connection,
        term::{CreatorNode, TermNode},
        work::WorkNode,
    },
};

/// Combinable work filters. All provided criteria must match.
#[derive(InputObject, Default)]
pub struct WorkFilterInput {
    /// Matches title, alternative titles, author and artist names, whatever the
    /// accents. When nothing matches, forgives small typos.
    #[graphql(validator(max_length = 200))]
    pub search: Option<String>,
    #[graphql(validator(max_items = 10))]
    pub types: Option<Vec<WorkType>>,
    #[graphql(validator(max_items = 10))]
    pub statuses: Option<Vec<WorkStatus>>,
    /// Works must have every listed genre.
    #[graphql(validator(max_items = 20))]
    pub genre_ids: Option<Vec<ID>>,
    /// Works must have none of these genres.
    #[graphql(validator(max_items = 20))]
    pub without_genre_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 20))]
    pub category_ids: Option<Vec<ID>>,
    #[graphql(validator(max_items = 20))]
    pub tag_ids: Option<Vec<ID>>,
    /// Author or artist.
    pub creator_id: Option<ID>,
    /// With a published chapter of this group.
    pub group_id: Option<ID>,
    /// Original language code, e.g. `ja`.
    #[graphql(validator(max_length = 16))]
    pub language: Option<String>,
    /// Administrative: publication statuses to include (default: published). Requires `works.manage`.
    #[graphql(validator(max_items = 3))]
    pub publication_statuses: Option<Vec<PublicationStatus>>,
    /// Administrative: include soft-deleted works. Requires `works.manage`.
    pub include_deleted: Option<bool>,
    /// Administrative: only soft-deleted works (trash). Requires `works.manage`.
    pub only_deleted: Option<bool>,
}

impl WorkFilterInput {
    fn into_filter(self) -> GqlResult<WorkFilter> {
        Ok(WorkFilter {
            search: self.search,
            types: self
                .types
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
            statuses: self
                .statuses
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
            genre_ids: parse_ids(self.genre_ids.as_deref(), "genreIds")?,
            without_genre_ids: parse_ids(self.without_genre_ids.as_deref(), "withoutGenreIds")?,
            category_ids: parse_ids(self.category_ids.as_deref(), "categoryIds")?,
            tag_ids: parse_ids(self.tag_ids.as_deref(), "tagIds")?,
            creator_id: self
                .creator_id
                .as_ref()
                .map(|id| parse_id(id, "creatorId"))
                .transpose()?,
            group_id: self
                .group_id
                .as_ref()
                .map(|id| parse_id(id, "groupId"))
                .transpose()?,
            language: self.language,
            publication_statuses: self
                .publication_statuses
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
            include_deleted: self.include_deleted.unwrap_or(false),
            only_deleted: self.only_deleted.unwrap_or(false),
        })
    }
}

#[derive(Default)]
pub struct CatalogQuery;

#[Object]
impl CatalogQuery {
    /// A work by `id` or `slug`. Returns `null` when missing or not visible to the caller.
    async fn work(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        #[graphql(validator(max_length = 120))] slug: Option<String>,
    ) -> GqlResult<Option<WorkNode>> {
        let app = ctx.app();
        let work = match (id, slug) {
            (Some(id), _) => app
                .get_work(ctx.actor(), parse_id(&id, "id")?)
                .await
                .gql()?,
            (None, Some(slug)) => app.get_work_by_slug(ctx.actor(), &slug).await.gql()?,
            (None, None) => return Err(invalid("id", "provide id or slug")),
        };
        Ok(work.map(WorkNode))
    }

    /// Paginated catalog listing (max 100 per page).
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn works(
        &self,
        ctx: &Context<'_>,
        filter: Option<WorkFilterInput>,
        #[graphql(default)] sort: WorkSort,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<WorkNode>> {
        let filter = filter.unwrap_or_default().into_filter()?;
        let page = ctx
            .app()
            .list_works(
                ctx.actor(),
                filter,
                sort.into(),
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, WorkNode))
    }

    /// Authors and artists ordered by name. Deleted ones require `taxonomy.manage`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn creators(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 100))] search: Option<String>,
        #[graphql(default = false)] include_deleted: bool,
        #[graphql(default = false)] only_deleted: bool,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<CreatorNode>> {
        let page = ctx
            .app()
            .list_creators(
                ctx.actor(),
                search,
                include_deleted,
                only_deleted,
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, CreatorNode))
    }

    async fn creator(&self, ctx: &Context<'_>, id: ID) -> GqlResult<Option<CreatorNode>> {
        let c = ctx
            .app()
            .get_creator(ctx.actor(), parse_id(&id, "id")?)
            .await
            .gql()?;
        Ok(c.map(CreatorNode))
    }

    async fn genres(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = false)] include_deleted: bool,
    ) -> GqlResult<Vec<TermNode>> {
        terms(ctx, DomainTaxonomyKind::Genre, include_deleted).await
    }

    async fn categories(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = false)] include_deleted: bool,
    ) -> GqlResult<Vec<TermNode>> {
        terms(ctx, DomainTaxonomyKind::Category, include_deleted).await
    }

    async fn tags(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = false)] include_deleted: bool,
    ) -> GqlResult<Vec<TermNode>> {
        terms(ctx, DomainTaxonomyKind::Tag, include_deleted).await
    }
}

async fn terms(
    ctx: &Context<'_>,
    kind: DomainTaxonomyKind,
    include_deleted: bool,
) -> GqlResult<Vec<TermNode>> {
    let list = ctx
        .app()
        .list_terms(ctx.actor(), kind, include_deleted)
        .await
        .gql()?;
    Ok(list.into_iter().map(TermNode).collect())
}
