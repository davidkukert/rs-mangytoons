use application::{ads as app, content::UploadFile};
use async_graphql::{Context, Object, Upload, ID};

use super::content::read_uploads;
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{parse_id, parse_ids},
    types::ads::{AdInput, AdNode},
};

fn read(ctx: &Context<'_>, file: Option<Upload>) -> GqlResult<Option<UploadFile>> {
    Ok(read_uploads(ctx, file.into_iter().collect())?.pop())
}

#[derive(Default)]
pub struct AdQuery;

#[Object]
impl AdQuery {
    /// Every ad, newest first. Requires `ads.manage`, like all of these.
    #[graphql(complexity = "20 * child_complexity")]
    async fn ads(&self, ctx: &Context<'_>) -> GqlResult<Vec<AdNode>> {
        let list = ctx.app().ads(ctx.actor()).await.gql()?;
        Ok(list.into_iter().map(Into::into).collect())
    }

    /// Whether ads show at all. Off until someone turns them on.
    async fn ads_enabled(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app().ads_enabled(ctx.actor()).await.gql()
    }
}

#[derive(Default)]
pub struct AdMutation;

#[Object]
impl AdMutation {
    /// Creates an ad, or changes one (multipart when it has images).
    async fn save_ad(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        input: AdInput,
    ) -> GqlResult<AdNode> {
        let id = id.map(|i| parse_id(&i, "id")).transpose()?;
        let input = app::AdInput {
            advertiser: input.advertiser,
            category: input.category.into(),
            confirms_allowed: input.confirms_allowed,
            alt_text: input.alt_text,
            link_url: input.link_url,
            positions: input.positions.into_iter().map(Into::into).collect(),
            genre_ids: parse_ids(Some(&input.genre_ids), "genreIds")?,
            weight: input.weight,
            starts_at: input.starts_at,
            ends_at: input.ends_at,
            image: read(ctx, input.image)?,
            mobile_image: read(ctx, input.mobile_image)?,
            remove_mobile_image: input.remove_mobile_image,
        };
        let ad = ctx.app().save_ad(ctx.actor(), id, input).await.gql()?;
        Ok(ad.into())
    }

    async fn set_ad_paused(&self, ctx: &Context<'_>, id: ID, paused: bool) -> GqlResult<AdNode> {
        let ad = ctx
            .app()
            .set_ad_paused(ctx.actor(), parse_id(&id, "id")?, paused)
            .await
            .gql()?;
        Ok(ad.into())
    }

    /// Turns every ad on or off at once.
    async fn set_ads_enabled(&self, ctx: &Context<'_>, enabled: bool) -> GqlResult<bool> {
        ctx.app()
            .set_ads_enabled(ctx.actor(), enabled)
            .await
            .gql()?;
        Ok(enabled)
    }

    /// Its images go too. To keep it for later, pause it.
    async fn delete_ad(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        ctx.app()
            .delete_ad(ctx.actor(), parse_id(&id, "id")?)
            .await
            .gql()?;
        Ok(true)
    }
}
