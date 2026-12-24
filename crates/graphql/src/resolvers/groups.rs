use application::PageRequest;
use async_graphql::{Context, InputObject, Object, Upload, ID};
use domain::group::{GroupDraft, GroupLink};

use super::content::read_uploads;
use crate::{
    context::CtxExt,
    error::{invalid, GqlResult, ResultExt},
    scalars::{parse_id, parse_ids},
    types::{content::ChapterNode, enums::GroupStatus, group::GroupNode, pagination::Connection},
};

#[derive(Default)]
pub struct GroupQuery;

#[Object]
impl GroupQuery {
    /// Groups that translate, by name. A `status` requires `groups.manage`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn groups(
        &self,
        ctx: &Context<'_>,
        #[graphql(default, validator(max_length = 80))] search: String,
        status: Option<GroupStatus>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<GroupNode>> {
        let page = ctx
            .app()
            .list_groups(
                ctx.actor(),
                &search,
                status.map(Into::into),
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, GroupNode))
    }

    /// By `id` or `slug`. `null` when missing, or suspended (except for
    /// `groups.manage`).
    async fn group(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        #[graphql(validator(max_length = 120))] slug: Option<String>,
    ) -> GqlResult<Option<GroupNode>> {
        let app = ctx.app();
        let found = match (id, slug) {
            (Some(id), _) => app.get_group(ctx.actor(), parse_id(&id, "id")?).await,
            (None, Some(slug)) => app.get_group_by_slug(ctx.actor(), &slug).await,
            (None, None) => return Err(invalid("id", "provide id or slug")),
        };
        Ok(found.gql()?.map(GroupNode))
    }
}

#[derive(InputObject)]
pub struct GroupLinkInput {
    #[graphql(validator(max_length = 40))]
    pub label: String,
    /// Only https.
    #[graphql(validator(max_length = 300))]
    pub url: String,
}

/// Everything that is written about a group: what is left out is cleared.
#[derive(InputObject)]
pub struct GroupInput {
    #[graphql(validator(max_length = 80))]
    pub name: String,
    /// In the address of its page. Empty: made from the name.
    #[graphql(default, validator(max_length = 120))]
    pub slug: String,
    #[graphql(default, validator(max_length = 2000))]
    pub description: String,
    /// Up to 6.
    #[graphql(default, validator(max_items = 6))]
    pub links: Vec<GroupLinkInput>,
    /// Where people give to the group, outside of the site. Only https.
    #[graphql(default, validator(max_length = 300))]
    pub donation_url: String,
}

impl From<GroupInput> for GroupDraft {
    fn from(i: GroupInput) -> Self {
        Self {
            slug: i.slug,
            name: i.name,
            description: i.description,
            links: i
                .links
                .into_iter()
                .map(|l| GroupLink {
                    label: l.label,
                    url: l.url,
                })
                .collect(),
            donation_url: i.donation_url,
        }
    }
}

#[derive(Default)]
pub struct GroupMutation;

#[Object]
impl GroupMutation {
    /// Creates a group or, with `id`, changes it. Requires `groups.manage`.
    async fn save_group(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        input: GroupInput,
    ) -> GqlResult<GroupNode> {
        let id = id.as_ref().map(|id| parse_id(id, "id")).transpose()?;
        let group = ctx.app().save_group(ctx.actor(), id, input.into()).await;
        Ok(GroupNode(group.gql()?))
    }

    /// Suspending requires a `note`. Requires `groups.manage`.
    async fn set_group_status(
        &self,
        ctx: &Context<'_>,
        id: ID,
        status: GroupStatus,
        #[graphql(default, validator(max_length = 1000))] note: String,
    ) -> GqlResult<GroupNode> {
        let id = parse_id(&id, "id")?;
        let group = ctx
            .app()
            .set_group_status(ctx.actor(), id, status.into(), &note)
            .await;
        Ok(GroupNode(group.gql()?))
    }

    /// Replaces the picture; without a file, takes it away. Requires `groups.manage`.
    async fn set_group_logo(
        &self,
        ctx: &Context<'_>,
        id: ID,
        file: Option<Upload>,
    ) -> GqlResult<GroupNode> {
        let id = parse_id(&id, "id")?;
        let file = read_uploads(ctx, file.into_iter().collect())?.pop();
        let group = ctx.app().set_group_logo(ctx.actor(), id, file).await;
        Ok(GroupNode(group.gql()?))
    }

    /// Replaces who is credited in up to 500 chapters, in order. Without
    /// groups, nobody is. Requires `groups.manage`.
    async fn credit_chapters(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_items = 500))] chapter_ids: Vec<ID>,
        #[graphql(validator(max_items = 5))] group_ids: Vec<ID>,
    ) -> GqlResult<Vec<ChapterNode>> {
        let chapters = parse_ids(Some(&chapter_ids), "chapterIds")?;
        let groups = parse_ids(Some(&group_ids), "groupIds")?;
        let list = ctx
            .app()
            .credit_chapters(ctx.actor(), &chapters, &groups)
            .await;
        Ok(list.gql()?.into_iter().map(ChapterNode).collect())
    }
}
