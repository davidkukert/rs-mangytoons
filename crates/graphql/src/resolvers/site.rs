use application::pages::PageText;
use async_graphql::{Context, Object, SimpleObject};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::DateTime,
    types::enums::SitePage,
};

/// Choices that hold for the whole site.
#[derive(SimpleObject)]
pub struct SiteSettings {
    /// Works for adults can be published. Starts off.
    pub adult_works: bool,
    /// Published works that nobody sees while they are off.
    pub off_air: i64,
    /// The panel only opens for who signs in with two steps. Starts off.
    pub two_factor_for_staff: bool,
    /// Active accounts with access to the panel and without the second step.
    pub staff_without_two_factor: i64,
    /// Older Android apps ask to be updated before anything else. Starts empty.
    pub app_min_version: Option<String>,
}

impl From<application::site::SiteSettings> for SiteSettings {
    fn from(s: application::site::SiteSettings) -> Self {
        Self {
            adult_works: s.adult_works,
            off_air: s.off_air,
            two_factor_for_staff: s.two_factor_for_staff,
            staff_without_two_factor: s.staff_without_two_factor,
            app_min_version: s.app_min_version,
        }
    }
}

/// The text of a public page: `## ` for titles, `- ` or `1. ` for lists,
/// `**bold**` and `[text](address)`. A line with only `{contato}` is the
/// contact of the site.
#[derive(SimpleObject)]
#[graphql(name = "SitePageText")]
pub struct SitePageNode {
    pub body: String,
    /// Empty while it is the text that comes with the site.
    pub updated_at: Option<DateTime>,
}

impl From<PageText> for SitePageNode {
    fn from(p: PageText) -> Self {
        Self {
            body: p.body,
            updated_at: p.updated_at,
        }
    }
}

#[derive(Default)]
pub struct SiteQuery;

#[Object]
impl SiteQuery {
    /// The oldest Android app that still works here, or nothing. Public.
    async fn app_min_version(&self, ctx: &Context<'_>) -> GqlResult<Option<String>> {
        ctx.app().app_min_version().await.gql()
    }

    /// Public.
    async fn site_page(&self, ctx: &Context<'_>, page: SitePage) -> GqlResult<SitePageNode> {
        Ok(ctx.app().site_page(page.into()).await.gql()?.into())
    }

    /// Requires `security.manage`, like the changes.
    async fn site_settings(&self, ctx: &Context<'_>) -> GqlResult<SiteSettings> {
        Ok(ctx.app().site_settings(ctx.actor()).await.gql()?.into())
    }
}

#[derive(Default)]
pub struct SiteMutation;

#[Object]
impl SiteMutation {
    /// Off: works for adults can't be published, and the published ones go off
    /// the air without losing anything. Turning it on needs
    /// `takesResponsibility`, for the age check that the law asks for.
    async fn set_adult_works(
        &self,
        ctx: &Context<'_>,
        enabled: bool,
        #[graphql(default)] takes_responsibility: bool,
    ) -> GqlResult<SiteSettings> {
        Ok(ctx
            .app()
            .set_adult_works(ctx.actor(), enabled, takes_responsibility)
            .await
            .gql()?
            .into())
    }

    /// Such as `0.8.0`, at most the version of the API. Empty: every app works.
    async fn set_app_min_version(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 20))] version: Option<String>,
    ) -> GqlResult<SiteSettings> {
        Ok(ctx
            .app()
            .set_app_min_version(ctx.actor(), version.as_deref())
            .await
            .gql()?
            .into())
    }

    /// Without `body`, the original text comes back. Requires `pages.manage`.
    async fn save_site_page(
        &self,
        ctx: &Context<'_>,
        page: SitePage,
        body: Option<String>,
    ) -> GqlResult<SitePageNode> {
        Ok(ctx
            .app()
            .save_site_page(ctx.actor(), page.into(), body.as_deref())
            .await
            .gql()?
            .into())
    }

    /// Who turns it on needs to have the second step already.
    async fn set_two_factor_for_staff(
        &self,
        ctx: &Context<'_>,
        enabled: bool,
    ) -> GqlResult<SiteSettings> {
        Ok(ctx
            .app()
            .set_two_factor_for_staff(ctx.actor(), enabled)
            .await
            .gql()?
            .into())
    }
}
