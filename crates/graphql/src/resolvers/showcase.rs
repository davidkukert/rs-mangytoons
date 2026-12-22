use application::showcase as app;
use async_graphql::{Context, InputObject, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{parse_id, parse_ids, DateTime},
    types::{
        enums::AnnouncementTone,
        showcase::{AnnouncementNode, CollectionNode},
        work::WorkNode,
    },
};

fn optional_id(id: Option<ID>) -> GqlResult<Option<uuid::Uuid>> {
    id.map(|id| parse_id(&id, "id")).transpose()
}

#[derive(Default)]
pub struct ShowcaseQuery;

#[Object]
impl ShowcaseQuery {
    /// Highlights of the home page: the works chosen by the team or, without
    /// any, the most popular ones.
    #[graphql(complexity = "limit.clamp(1, 10) as usize * child_complexity")]
    async fn featured_works(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 5)] limit: i32,
    ) -> GqlResult<Vec<WorkNode>> {
        let list = ctx.app().featured_works(limit).await.gql()?;
        Ok(list.into_iter().map(WorkNode).collect())
    }

    /// The chosen highlights, also those readers can't open yet. Requires
    /// `showcase.manage`.
    #[graphql(complexity = "10 * child_complexity")]
    async fn featured_selection(&self, ctx: &Context<'_>) -> GqlResult<Vec<WorkNode>> {
        let list = ctx.app().featured_selection(ctx.actor()).await.gql()?;
        Ok(list.into_iter().map(WorkNode).collect())
    }

    /// Published collections with works, in the chosen order. All of them
    /// (`includeHidden`) require `showcase.manage`.
    #[graphql(complexity = "first.clamp(1, 50) as usize * child_complexity")]
    async fn collections(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 6)] first: i32,
        #[graphql(default = false)] include_hidden: bool,
        #[graphql(desc = "Only the ones that have this work.")] work_id: Option<ID>,
    ) -> GqlResult<Vec<CollectionNode>> {
        let work = work_id.map(|w| parse_id(&w, "workId")).transpose()?;
        let list = ctx
            .app()
            .collections(ctx.actor(), include_hidden, work, first)
            .await
            .gql()?;
        Ok(list.into_iter().map(CollectionNode).collect())
    }

    /// A collection by id or slug (`null` when missing or not published).
    async fn collection(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        slug: Option<String>,
    ) -> GqlResult<Option<CollectionNode>> {
        let id = optional_id(id)?;
        let found = ctx
            .app()
            .collection(ctx.actor(), id, slug.as_deref())
            .await
            .gql()?;
        Ok(found.map(CollectionNode))
    }

    /// Notices on show now, the most recent first. Past and future ones
    /// (`all`) require `showcase.manage`.
    async fn announcements(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = false)] all: bool,
    ) -> GqlResult<Vec<AnnouncementNode>> {
        let list = ctx.app().announcements(ctx.actor(), all).await.gql()?;
        Ok(list.into_iter().map(AnnouncementNode).collect())
    }
}

#[derive(InputObject)]
pub struct CollectionInput {
    #[graphql(validator(max_length = 80))]
    pub title: String,
    /// Generated from the title when omitted.
    #[graphql(validator(max_length = 120))]
    pub slug: Option<String>,
    #[graphql(default, validator(max_length = 500))]
    pub description: String,
    #[graphql(default = false)]
    pub is_published: bool,
    /// All the works, in order.
    #[graphql(validator(max_items = 100))]
    pub work_ids: Vec<ID>,
}

#[derive(InputObject)]
pub struct AnnouncementInput {
    #[graphql(validator(max_length = 300))]
    pub message: String,
    pub tone: AnnouncementTone,
    /// A path of the site (`/catalogo`) or an https address.
    #[graphql(validator(max_length = 500))]
    pub link_url: Option<String>,
    #[graphql(validator(max_length = 40))]
    pub link_label: Option<String>,
    /// When omitted: now, or unchanged.
    pub starts_at: Option<DateTime>,
    /// When omitted, the notice stays until someone ends it.
    pub ends_at: Option<DateTime>,
}

#[derive(Default)]
pub struct ShowcaseMutation;

/// Everything here requires `showcase.manage`.
#[Object]
impl ShowcaseMutation {
    /// Replaces the highlights of the home page, in order. An empty list goes
    /// back to the most popular works. Requires `showcase.manage`.
    async fn set_featured_works(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_items = 10))] work_ids: Vec<ID>,
    ) -> GqlResult<Vec<WorkNode>> {
        let ids = parse_ids(Some(&work_ids), "workIds")?;
        let list = ctx
            .app()
            .set_featured_works(ctx.actor(), &ids)
            .await
            .gql()?;
        Ok(list.into_iter().map(WorkNode).collect())
    }

    /// Creates (without `id`) or replaces a collection. Requires
    /// `showcase.manage`.
    async fn save_collection(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        input: CollectionInput,
    ) -> GqlResult<CollectionNode> {
        let input = app::CollectionInput {
            work_ids: parse_ids(Some(&input.work_ids), "workIds")?,
            title: input.title,
            slug: input.slug,
            description: input.description,
            is_published: input.is_published,
            credit: None,
        };
        let id = optional_id(id)?;
        Ok(CollectionNode(
            ctx.app()
                .save_collection(ctx.actor(), id, input)
                .await
                .gql()?,
        ))
    }

    /// Deletes the list for good; its works stay. Requires `showcase.manage`.
    async fn delete_collection(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().delete_collection(ctx.actor(), id).await.gql()?;
        Ok(true)
    }

    /// A new draft collection from a public list of a reader, with credit.
    /// Requires `showcase.manage`.
    async fn copy_list_to_collection(
        &self,
        ctx: &Context<'_>,
        list_id: ID,
    ) -> GqlResult<CollectionNode> {
        let list = parse_id(&list_id, "listId")?;
        Ok(CollectionNode(
            ctx.app()
                .copy_list_to_collection(ctx.actor(), list)
                .await
                .gql()?,
        ))
    }

    /// Order of the collections on the home page. Requires `showcase.manage`.
    async fn reorder_collections(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_items = 50))] ids: Vec<ID>,
    ) -> GqlResult<Vec<CollectionNode>> {
        let ids = parse_ids(Some(&ids), "ids")?;
        let list = ctx
            .app()
            .reorder_collections(ctx.actor(), &ids)
            .await
            .gql()?;
        Ok(list.into_iter().map(CollectionNode).collect())
    }

    /// Creates (without `id`) or replaces a notice. Requires `showcase.manage`.
    async fn save_announcement(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        input: AnnouncementInput,
    ) -> GqlResult<AnnouncementNode> {
        let input = app::AnnouncementInput {
            message: input.message,
            tone: input.tone.into(),
            link_url: input.link_url,
            link_label: input.link_label,
            starts_at: input.starts_at,
            ends_at: input.ends_at,
        };
        let id = optional_id(id)?;
        Ok(AnnouncementNode(
            ctx.app()
                .save_announcement(ctx.actor(), id, input)
                .await
                .gql()?,
        ))
    }

    /// Requires `showcase.manage`.
    async fn delete_announcement(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().delete_announcement(ctx.actor(), id).await.gql()?;
        Ok(true)
    }
}
