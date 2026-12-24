use application::PageRequest;
use async_graphql::{Context, Object, SimpleObject, ID};
use domain::{group::ScanGroup, Permission};

use super::{
    content::{ChapterNode, ImageNode},
    enums::GroupStatus,
    pagination::Connection,
};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{load_err, GroupTotalsKey, MediaKey},
    scalars::{id_of, DateTime},
};

pub struct GroupNode(pub ScanGroup);

/// The ones the viewer may see.
pub fn visible(ctx: &Context<'_>, list: Vec<ScanGroup>) -> Vec<GroupNode> {
    list.into_iter()
        .filter(|g| ctx.app().may_see_group(ctx.actor(), g))
        .map(GroupNode)
        .collect()
}

#[derive(SimpleObject)]
#[graphql(name = "GroupLink")]
pub struct GroupLinkNode {
    pub label: String,
    /// Always https.
    pub url: String,
}

impl GroupNode {
    async fn totals(&self, ctx: &Context<'_>) -> GqlResult<(i64, i64)> {
        Ok(ctx
            .loaders()
            .catalog
            .load_one(GroupTotalsKey(self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or_default())
    }
}

/// People who translate chapters together (scanlators).
#[Object(name = "ScanGroup")]
impl GroupNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn slug(&self) -> &str {
        &self.0.slug
    }
    async fn name(&self) -> &str {
        &self.0.name
    }
    async fn description(&self) -> &str {
        &self.0.description
    }
    /// Sites of the group, written by it.
    async fn links(&self) -> Vec<GroupLinkNode> {
        self.0
            .links
            .iter()
            .map(|l| GroupLinkNode {
                label: l.label.clone(),
                url: l.url.clone(),
            })
            .collect()
    }
    /// Where to give to the group, outside of the site.
    async fn donation_url(&self) -> Option<&str> {
        Some(self.0.donation_url.as_str()).filter(|u| !u.is_empty())
    }
    async fn status(&self) -> GroupStatus {
        self.0.status.into()
    }
    /// Why it has this status. `null` without `groups.manage`.
    async fn status_note(&self, ctx: &Context<'_>) -> Option<&str> {
        ctx.actor()
            .has(Permission::GroupsManage)
            .then_some(self.0.status_note.as_str())
    }
    async fn logo(&self, ctx: &Context<'_>) -> GqlResult<Option<ImageNode>> {
        let Some(id) = self.0.logo_media_id else {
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
    /// Works with published chapters of the group. To list them, use `works`
    /// with `groupId`.
    async fn work_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        Ok(self.totals(ctx).await?.0)
    }
    /// Its published chapters.
    async fn chapter_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        Ok(self.totals(ctx).await?.1)
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    /// Its published chapters, the latest first.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn chapters(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ChapterNode>> {
        let page = ctx
            .app()
            .group_chapters(self.0.id, PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, ChapterNode))
    }
}
