use application::{ads as app, content::UploadFile};
use async_graphql::{Context, Object, Upload, ID};

use super::content::read_uploads;
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{parse_id, parse_ids},
    types::ads::{
        AdDay, AdEvent, AdInput, AdNetwork, AdNode, AdPosition, Adsterra, BannerSet, NetworkUnit,
        PlaceAds, ServedAd,
    },
};

fn read(ctx: &Context<'_>, file: Option<Upload>) -> GqlResult<Option<UploadFile>> {
    Ok(read_uploads(ctx, file.into_iter().collect())?.pop())
}

#[derive(Default)]
pub struct AdQuery;

#[Object]
impl AdQuery {
    /// What goes in a place: an own ad, one of the network or neither, as when
    /// ads are off or the person is a subscriber. Public. The choice looks at
    /// the place and, on the pages of a work, at the work; never at who is
    /// reading.
    #[graphql(complexity = "5 + child_complexity")]
    async fn ad_place(
        &self,
        ctx: &Context<'_>,
        position: AdPosition,
        #[graphql(validator(max_length = 120))] work_slug: Option<String>,
        #[graphql(default, desc = "Asked by the Android app.")] app: bool,
    ) -> GqlResult<PlaceAds> {
        let p = ctx
            .app()
            .ad_place(ctx.actor(), position.into(), work_slug.as_deref(), app)
            .await
            .gql()?;
        Ok(PlaceAds {
            ad: p.own.map(ServedAd),
            banner: p.banner.map(|(phone, wide)| BannerSet {
                phone: phone.into(),
                wide: wide.map(Into::into),
            }),
            network: p.network.map(|n| NetworkUnit {
                client: n.client,
                slot: n.slot,
            }),
        })
    }

    /// Requires `ads.manage`.
    async fn ad_network(&self, ctx: &Context<'_>) -> GqlResult<AdNetwork> {
        Ok(ctx.app().ad_network(ctx.actor()).await.gql()?.into())
    }

    /// Requires `ads.manage`.
    async fn adsterra(&self, ctx: &Context<'_>) -> GqlResult<Adsterra> {
        Ok(ctx.app().adsterra(ctx.actor()).await.gql()?.into())
    }

    /// Results of the last days, oldest first; days without any are left out.
    /// Requires `ads.manage`, like the next ones.
    async fn ad_days(
        &self,
        ctx: &Context<'_>,
        id: ID,
        #[graphql(default = 30, validator(minimum = 1, maximum = 366))] days: i32,
    ) -> GqlResult<Vec<AdDay>> {
        let list = ctx
            .app()
            .ad_days(ctx.actor(), parse_id(&id, "id")?, days)
            .await
            .gql()?;
        Ok(list
            .into_iter()
            .map(|d| AdDay {
                day: d.day.to_string(),
                position: d.position.into(),
                views: d.views,
                clicks: d.clicks,
            })
            .collect())
    }

    /// Every ad, newest first.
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
    /// Adds one to the sums of the ad. Public; nothing about who did it is kept.
    async fn count_ad(
        &self,
        ctx: &Context<'_>,
        id: ID,
        position: AdPosition,
        event: AdEvent,
    ) -> GqlResult<bool> {
        ctx.app()
            .count_ad(
                ctx.actor(),
                parse_id(&id, "id")?,
                position.into(),
                event == AdEvent::Click,
            )
            .await
            .gql()?;
        Ok(true)
    }

    /// Creates an ad, or changes one (multipart when it has images). Requires
    /// `ads.manage`, like the next ones.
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

    /// Places left out only have own ads. The site must also be allowed to load
    /// the network (`ADSENSE_CLIENT` in the reader).
    async fn save_ad_network(&self, ctx: &Context<'_>, input: AdNetwork) -> GqlResult<AdNetwork> {
        let n = ctx.app().save_ad_network(ctx.actor(), input.into()).await;
        Ok(n.gql()?.into())
    }

    /// Places left out only have own ads. The reader must also have the address
    /// of the frame (`ADS_DOMAIN`).
    async fn save_adsterra(&self, ctx: &Context<'_>, input: Adsterra) -> GqlResult<Adsterra> {
        let n = ctx.app().save_adsterra(ctx.actor(), input.into()).await;
        Ok(n.gql()?.into())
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
