use async_graphql::{Context, Object, ID};
use domain::{
    identity::UserStatus,
    showcase::{Announcement, Collection, MAX_COLLECTION_WORKS},
    Permission,
};

use super::{enums::AnnouncementTone, work::WorkNode};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{load_err, CollectionCountKey, CollectionWorksKey, UserKey},
    scalars::{id_of, DateTime},
};

pub struct CollectionNode(pub Collection);

fn hidden_allowed(ctx: &Context<'_>, include_hidden: bool) -> GqlResult<()> {
    if include_hidden {
        ctx.actor().require(Permission::ShowcaseManage).gql()?;
    }
    Ok(())
}

/// A hand-picked, ordered list of works.
#[Object(name = "Collection")]
impl CollectionNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn slug(&self) -> &str {
        &self.0.slug
    }
    async fn title(&self) -> &str {
        &self.0.title
    }
    async fn description(&self) -> &str {
        &self.0.description
    }
    async fn is_published(&self) -> bool {
        self.0.is_published
    }
    async fn updated_at(&self) -> DateTime {
        self.0.updated_at
    }
    /// Display name of who made the list it was copied from.
    async fn credit(&self, ctx: &Context<'_>) -> GqlResult<Option<String>> {
        let Some(id) = self.0.credit_user_id else {
            return Ok(None);
        };
        let user = ctx
            .loaders()
            .users
            .load_one(UserKey(id))
            .await
            .map_err(load_err)?;
        Ok(user
            .filter(|u| u.status == UserStatus::Active)
            .map(|u| u.display_name))
    }
    /// Works in the chosen order. Unpublished ones (`includeHidden`) require
    /// `showcase.manage`.
    #[graphql(complexity = "first.clamp(1, 100) as usize * child_complexity")]
    async fn works(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 12)] first: i32,
        #[graphql(default = false)] include_hidden: bool,
    ) -> GqlResult<Vec<WorkNode>> {
        hidden_allowed(ctx, include_hidden)?;
        let works = ctx
            .loaders()
            .catalog
            .load_one(CollectionWorksKey {
                id: self.0.id,
                include_hidden,
                limit: i64::from(first).clamp(1, MAX_COLLECTION_WORKS as i64),
            })
            .await
            .map_err(load_err)?
            .unwrap_or_default();
        Ok(works.into_iter().map(WorkNode).collect())
    }
    async fn work_count(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = false)] include_hidden: bool,
    ) -> GqlResult<i64> {
        hidden_allowed(ctx, include_hidden)?;
        Ok(ctx
            .loaders()
            .catalog
            .load_one(CollectionCountKey {
                id: self.0.id,
                include_hidden,
            })
            .await
            .map_err(load_err)?
            .unwrap_or(0))
    }
}

pub struct AnnouncementNode(pub Announcement);

/// A notice for every reader.
#[Object(name = "Announcement")]
impl AnnouncementNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn message(&self) -> &str {
        &self.0.message
    }
    async fn tone(&self) -> AnnouncementTone {
        self.0.tone.into()
    }
    /// A path of the site or an https address.
    async fn link_url(&self) -> Option<&str> {
        self.0.link_url.as_deref()
    }
    async fn link_label(&self) -> Option<&str> {
        self.0.link_label.as_deref()
    }
    async fn starts_at(&self) -> DateTime {
        self.0.starts_at
    }
    /// `null`: until someone ends it.
    async fn ends_at(&self) -> Option<DateTime> {
        self.0.ends_at
    }
    /// Readers see it now.
    async fn is_active(&self) -> bool {
        self.0.is_active(chrono::Utc::now())
    }
}
