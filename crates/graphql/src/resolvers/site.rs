use async_graphql::{Context, Object, SimpleObject};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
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

#[derive(Default)]
pub struct SiteQuery;

#[Object]
impl SiteQuery {
    /// The oldest Android app that still works here, or nothing. Public.
    async fn app_min_version(&self, ctx: &Context<'_>) -> GqlResult<Option<String>> {
        ctx.app().app_min_version().await.gql()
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
