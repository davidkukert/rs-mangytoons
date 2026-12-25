use async_graphql::{ComplexObject, Context, Enum, InputObject, Object, SimpleObject, Upload, ID};
use uuid::Uuid;

use super::content::ImageNode;
use crate::{
    context::CtxExt,
    error::GqlResult,
    loaders::{load_err, MediaKey},
    scalars::{id_of, DateTime},
};

/// Where an ad may be. Never between the pages of a chapter.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::ads::AdPosition")]
pub enum AdPosition {
    Home,
    Catalog,
    Work,
    ChapterEnd,
}

/// What is advertised. Betting, alcohol, tobacco and adult content are
/// forbidden, so they aren't here.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::ads::AdCategory")]
pub enum AdCategory {
    Books,
    Games,
    Events,
    Education,
    Technology,
    Fashion,
    Food,
    Services,
    Causes,
    Other,
}

/// An ad sold by the site itself, as the panel sees it.
#[derive(SimpleObject)]
#[graphql(complex, name = "Ad")]
pub struct AdNode {
    pub id: ID,
    pub advertiser: String,
    pub category: AdCategory,
    pub alt_text: String,
    pub link_url: String,
    pub positions: Vec<AdPosition>,
    /// On pages of a work, only in works of these genres; empty: any.
    pub genre_ids: Vec<ID>,
    /// How often it comes up next to the others, 1 to 10.
    pub weight: i32,
    pub is_paused: bool,
    pub starts_at: DateTime,
    pub ends_at: Option<DateTime>,
    /// Times seen and clicked since it was created.
    pub views: i64,
    pub clicks: i64,
    #[graphql(skip)]
    pub image_id: Uuid,
    #[graphql(skip)]
    pub mobile_image_id: Option<Uuid>,
}

async fn image(ctx: &Context<'_>, id: Uuid) -> GqlResult<Option<ImageNode>> {
    let media = ctx
        .loaders()
        .catalog
        .load_one(MediaKey(id))
        .await
        .map_err(load_err)?;
    Ok(media.map(|m| ImageNode::signed(ctx.app(), &m)))
}

#[ComplexObject]
impl AdNode {
    async fn image(&self, ctx: &Context<'_>) -> GqlResult<Option<ImageNode>> {
        image(ctx, self.image_id).await
    }

    /// For phones; without it, they get the other one.
    async fn mobile_image(&self, ctx: &Context<'_>) -> GqlResult<Option<ImageNode>> {
        match self.mobile_image_id {
            Some(id) => image(ctx, id).await,
            None => Ok(None),
        }
    }
}

impl From<domain::ads::Ad> for AdNode {
    fn from(a: domain::ads::Ad) -> Self {
        Self {
            id: id_of(a.id),
            advertiser: a.advertiser,
            category: a.category.into(),
            alt_text: a.alt_text,
            link_url: a.link_url,
            positions: a.positions.into_iter().map(Into::into).collect(),
            genre_ids: a.genre_ids.into_iter().map(id_of).collect(),
            weight: a.weight,
            is_paused: a.is_paused,
            starts_at: a.starts_at,
            ends_at: a.ends_at,
            views: a.views,
            clicks: a.clicks,
            image_id: a.image_id,
            mobile_image_id: a.mobile_image_id,
        }
    }
}

/// An ad as readers get it.
pub struct ServedAd(pub domain::ads::Ad);

#[Object]
impl ServedAd {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }

    /// What the image says.
    async fn alt_text(&self) -> &str {
        &self.0.alt_text
    }

    /// A path of the site or an https address.
    async fn link_url(&self) -> &str {
        &self.0.link_url
    }

    async fn image(&self, ctx: &Context<'_>) -> GqlResult<Option<ImageNode>> {
        image(ctx, self.0.image_id).await
    }

    /// For phones; without it, they get the other one.
    async fn mobile_image(&self, ctx: &Context<'_>) -> GqlResult<Option<ImageNode>> {
        match self.0.mobile_image_id {
            Some(id) => image(ctx, id).await,
            None => Ok(None),
        }
    }
}

/// What goes in a place for who is reading.
#[derive(SimpleObject)]
pub struct PlaceAds {
    pub ad: Option<ServedAd>,
    /// It goes before `ad`, but only in a browser and after the person accepts.
    pub network: Option<NetworkUnit>,
    /// Of Adsterra, also before `ad` and only after the person accepts. Goes in
    /// a frame of an address of its own.
    pub banner: Option<BannerSet>,
}

#[derive(SimpleObject)]
pub struct BannerSet {
    pub phone: Banner,
    /// Without it, wide screens get the other one.
    pub wide: Option<Banner>,
}

#[derive(SimpleObject)]
pub struct Banner {
    pub key: String,
    pub width: i32,
    pub height: i32,
}

impl From<application::ads::Banner> for Banner {
    fn from(b: application::ads::Banner) -> Self {
        Self {
            key: b.key,
            width: b.width,
            height: b.height,
        }
    }
}

/// An ad unit of the network (Google AdSense).
#[derive(SimpleObject)]
pub struct NetworkUnit {
    pub client: String,
    pub slot: String,
}

/// Which ads a place has.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::ads::AdSource")]
pub enum AdSource {
    Own,
    Network,
    /// The network only when there is no own ad.
    OwnFirst,
}

#[derive(SimpleObject, InputObject)]
#[graphql(input_name = "AdPlaceInput")]
pub struct AdPlace {
    pub position: AdPosition,
    /// `CHAPTER_END` only takes `OWN`.
    pub source: AdSource,
    /// Number of the ad unit in the network.
    #[graphql(validator(max_length = 20))]
    pub slot: Option<String>,
}

/// Google AdSense. Off until someone turns it on.
#[derive(SimpleObject, InputObject)]
#[graphql(input_name = "AdNetworkInput")]
pub struct AdNetwork {
    pub enabled: bool,
    /// Code of the account, `ca-pub-` and 16 digits.
    #[graphql(validator(max_length = 30))]
    pub client: Option<String>,
    #[graphql(validator(max_items = 10))]
    pub places: Vec<AdPlace>,
}

impl From<domain::ads::AdNetwork> for AdNetwork {
    fn from(n: domain::ads::AdNetwork) -> Self {
        Self {
            enabled: n.enabled,
            client: n.client,
            places: n
                .places
                .into_iter()
                .map(|p| AdPlace {
                    position: p.position.into(),
                    source: p.source.into(),
                    slot: p.slot,
                })
                .collect(),
        }
    }
}

impl From<AdNetwork> for domain::ads::AdNetwork {
    fn from(n: AdNetwork) -> Self {
        let clean = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        Self {
            enabled: n.enabled,
            client: clean(n.client),
            places: n
                .places
                .into_iter()
                .map(|p| domain::ads::AdPlace {
                    position: p.position.into(),
                    source: p.source.into(),
                    slot: clean(p.slot),
                })
                .collect(),
        }
    }
}

#[derive(SimpleObject, InputObject)]
#[graphql(input_name = "BannerPlaceInput")]
pub struct BannerPlace {
    pub position: AdPosition,
    pub source: AdSource,
    /// Key of the banner for phones: 32 digits from 0 to f.
    #[graphql(validator(max_length = 40))]
    pub phone_key: Option<String>,
    /// That banner is 300x250; otherwise, 320x50.
    pub phone_tall: bool,
    /// Key of the 728x90 banner, for wide screens.
    #[graphql(validator(max_length = 40))]
    pub wide_key: Option<String>,
}

/// Adsterra, only with banners. Off until someone turns it on.
#[derive(SimpleObject, InputObject)]
#[graphql(input_name = "AdsterraInput")]
pub struct Adsterra {
    /// In the site; not together with Google.
    pub site: bool,
    /// In the Android app.
    pub app: bool,
    #[graphql(validator(max_items = 10))]
    pub places: Vec<BannerPlace>,
}

impl From<domain::ads::Adsterra> for Adsterra {
    fn from(n: domain::ads::Adsterra) -> Self {
        let place = |p: domain::ads::BannerPlace| BannerPlace {
            position: p.position.into(),
            source: p.source.into(),
            phone_key: p.phone_key,
            phone_tall: p.phone_tall,
            wide_key: p.wide_key,
        };
        Self {
            site: n.site,
            app: n.app,
            places: n.places.into_iter().map(place).collect(),
        }
    }
}

impl From<Adsterra> for domain::ads::Adsterra {
    fn from(n: Adsterra) -> Self {
        let clean = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let place = |p: BannerPlace| domain::ads::BannerPlace {
            position: p.position.into(),
            source: p.source.into(),
            phone_key: clean(p.phone_key),
            phone_tall: p.phone_tall,
            wide_key: clean(p.wide_key),
        };
        Self {
            site: n.site,
            app: n.app,
            places: n.places.into_iter().map(place).collect(),
        }
    }
}

/// What happened in a place in a day of Brasília. Only sums are kept.
#[derive(SimpleObject)]
pub struct AdDay {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub position: AdPosition,
    pub views: i64,
    pub clicks: i64,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum AdEvent {
    /// At least half of it was on the screen for a second.
    View,
    Click,
}

#[derive(InputObject)]
pub struct AdInput {
    #[graphql(validator(max_length = 80))]
    pub advertiser: String,
    pub category: AdCategory,
    /// That it isn't betting, alcohol, tobacco or adult content. Must be true.
    pub confirms_allowed: bool,
    /// What the image says, for who can't see it.
    #[graphql(validator(max_length = 200))]
    pub alt_text: String,
    #[graphql(validator(max_length = 500))]
    pub link_url: String,
    #[graphql(validator(max_items = 10))]
    pub positions: Vec<AdPosition>,
    #[graphql(default, validator(max_items = 20))]
    pub genre_ids: Vec<ID>,
    pub weight: i32,
    /// Without it: now, or as it was.
    pub starts_at: Option<DateTime>,
    /// Without it: until paused.
    pub ends_at: Option<DateTime>,
    /// JPEG, PNG or WebP that doesn't move, up to 500 KB, 600 px wide or more
    /// and 2 to 10 times wider than tall. Required in a new ad.
    pub image: Option<Upload>,
    /// For phones: 300 px wide or more, from square to 10 times wider.
    pub mobile_image: Option<Upload>,
    #[graphql(default)]
    pub remove_mobile_image: bool,
}
