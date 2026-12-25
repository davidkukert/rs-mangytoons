//! Ads sold by the site itself.

use chrono::Utc;
use domain::{ads::*, audit::diff, content::MediaKind, Permission, Timestamp};
use infrastructure::{
    images,
    repos::{self, ads::AdDay},
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    auth::ip_key,
    catalog_admin::dedup,
    content::{Prepared, UploadFile},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

pub struct AdInput {
    pub advertiser: String,
    pub category: AdCategory,
    /// Whoever saves it says that it isn't of a forbidden kind.
    pub confirms_allowed: bool,
    pub alt_text: String,
    pub link_url: String,
    pub positions: Vec<AdPosition>,
    pub genre_ids: Vec<Uuid>,
    pub weight: i32,
    /// Empty: now, or as it was.
    pub starts_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    pub image: Option<UploadFile>,
    pub mobile_image: Option<UploadFile>,
    pub remove_mobile_image: bool,
}

/// An ad unit of the network.
pub struct NetworkUnit {
    pub client: String,
    pub slot: String,
}

/// A banner of Adsterra.
pub struct Banner {
    pub key: String,
    pub width: i32,
    pub height: i32,
}

/// With both, the network goes first: the own ad is for who doesn't accept it.
#[derive(Default)]
pub struct PlaceAds {
    pub own: Option<Ad>,
    pub network: Option<NetworkUnit>,
    /// For phones and, when there is one, for wide screens.
    pub banner: Option<(Banner, Option<Banner>)>,
}

const ONE_NETWORK: &str = "the site takes one network at a time";

impl App {
    pub async fn ads(&self, actor: &Actor) -> AppResult<Vec<Ad>> {
        actor.require(Permission::AdsManage)?;
        Ok(repos::ads::all(&self.db).await?)
    }

    pub async fn ads_enabled(&self, actor: &Actor) -> AppResult<bool> {
        actor.require(Permission::AdsManage)?;
        Ok(repos::ads::enabled(&self.db).await?)
    }

    /// Turns every ad on or off at once.
    pub async fn set_ads_enabled(&self, actor: &Actor, enabled: bool) -> AppResult<()> {
        actor.require(Permission::AdsManage)?;
        let mut tx = self.db.begin().await?;
        if repos::ads::set_enabled(&mut *tx, enabled).await? {
            let action = if enabled {
                "ads.enabled"
            } else {
                "ads.disabled"
            };
            audit::record(&mut *tx, actor, action, "ad", None, json!({})).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// What goes in a place. Who has access as a subscriber, bought or given,
    /// sees nothing. Nothing else about the person counts.
    pub async fn ad_place(
        &self,
        actor: &Actor,
        position: AdPosition,
        work_slug: Option<&str>,
        in_app: bool,
    ) -> AppResult<PlaceAds> {
        if let Some(user) = actor.user_id {
            if repos::billing::access_until(&self.db, user)
                .await?
                .is_some()
            {
                return Ok(PlaceAds::default());
            }
        }
        let own = repos::ads::pick(&self.db, position, work_slug).await?;
        let network = if position.takes_network() {
            repos::ads::network_unit(&self.db, position, work_slug).await?
        } else {
            None
        };
        let banner = repos::ads::banner(&self.db, position, work_slug, in_app).await?;
        let size = |key, width, height| Banner { key, width, height };
        Ok(PlaceAds {
            banner: banner
                .filter(|(source, ..)| *source == AdSource::Network || own.is_none())
                .map(|(_, phone, tall, wide)| {
                    let phone = match tall {
                        true => size(phone, 300, 250),
                        false => size(phone, 320, 50),
                    };
                    (phone, wide.map(|k| size(k, 728, 90)))
                }),
            network: network
                .filter(|(source, ..)| *source == AdSource::Network || own.is_none())
                .map(|(_, client, slot)| NetworkUnit { client, slot }),
            own,
        })
    }

    pub async fn ad_network(&self, actor: &Actor) -> AppResult<AdNetwork> {
        actor.require(Permission::AdsManage)?;
        Ok(repos::ads::network(&mut *self.db.acquire().await?).await?)
    }

    pub async fn save_ad_network(&self, actor: &Actor, input: AdNetwork) -> AppResult<AdNetwork> {
        actor.require(Permission::AdsManage)?;
        input.validate()?;
        let mut tx = self.db.begin().await?;
        repos::ads::lock(&mut tx).await?;
        if input.enabled && repos::ads::adsterra(&mut tx).await?.site {
            return Err(AppError::Conflict(ONE_NETWORK.into()));
        }
        let before = repos::ads::network(&mut tx).await?;
        repos::ads::set_network(&mut tx, &input).await?;
        let after = repos::ads::network(&mut tx).await?;
        let (b, a) = (json!(before), json!(after));
        if a != b {
            audit::record(
                &mut *tx,
                actor,
                "ads.network_updated",
                "ad",
                None,
                diff(&b, &a),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(after)
    }

    pub async fn adsterra(&self, actor: &Actor) -> AppResult<Adsterra> {
        actor.require(Permission::AdsManage)?;
        Ok(repos::ads::adsterra(&mut *self.db.acquire().await?).await?)
    }

    pub async fn save_adsterra(&self, actor: &Actor, input: Adsterra) -> AppResult<Adsterra> {
        actor.require(Permission::AdsManage)?;
        input.validate()?;
        let mut tx = self.db.begin().await?;
        repos::ads::lock(&mut tx).await?;
        if input.site && repos::ads::network(&mut tx).await?.enabled {
            return Err(AppError::Conflict(ONE_NETWORK.into()));
        }
        let before = repos::ads::adsterra(&mut tx).await?;
        repos::ads::set_adsterra(&mut tx, &input).await?;
        let after = repos::ads::adsterra(&mut tx).await?;
        let (b, a) = (json!(before), json!(after));
        if a != b {
            let changes = diff(&b, &a);
            audit::record(&mut *tx, actor, "ads.adsterra_updated", "ad", None, changes).await?;
        }
        tx.commit().await?;
        Ok(after)
    }

    /// Adds one to the sums. Too many from the same address don't count.
    pub async fn count_ad(
        &self,
        actor: &Actor,
        id: Uuid,
        position: AdPosition,
        click: bool,
    ) -> AppResult<()> {
        let key = format!("ads:{click}:{}", ip_key(actor));
        let limit = if click {
            policy::AD_CLICKS_PER_IP
        } else {
            policy::AD_VIEWS_PER_IP
        };
        if self.rate_limiter.hit(&key, limit).is_ok() {
            repos::ads::count_event(&self.db, id, position, click).await?;
        }
        Ok(())
    }

    pub async fn ad_days(&self, actor: &Actor, id: Uuid, days: i32) -> AppResult<Vec<AdDay>> {
        actor.require(Permission::AdsManage)?;
        Ok(repos::ads::days(&self.db, id, days.clamp(1, 366)).await?)
    }

    fn prepare_ad_image(&self, file: UploadFile, mobile: bool) -> AppResult<(Prepared, Vec<u8>)> {
        let field = if mobile { "mobileImage" } else { "image" };
        let info = images::inspect(&file.bytes, MAX_IMAGE_BYTES)
            .map_err(|e| AppError::validation(field, &e.to_string()))?;
        if images::is_animated(&file.bytes) {
            return Err(AppError::validation(
                field,
                "must be a still image (JPEG, PNG or WebP)",
            ));
        }
        check_image(mobile, info.width, info.height)?;
        self.prepare_uploads(vec![file], "ads")?
            .pop()
            .ok_or_else(|| AppError::validation(field, "missing upload"))
    }

    pub async fn save_ad(&self, actor: &Actor, id: Option<Uuid>, input: AdInput) -> AppResult<Ad> {
        actor.require(Permission::AdsManage)?;
        if !input.confirms_allowed {
            return Err(AppError::validation(
                "confirmsAllowed",
                "confirm that it isn't of a forbidden kind",
            ));
        }
        let mut files = Vec::new();
        let image = input
            .image
            .map(|f| self.prepare_ad_image(f, false))
            .transpose()?;
        let mobile = input
            .mobile_image
            .map(|f| self.prepare_ad_image(f, true))
            .transpose()?;
        let new_image = image.as_ref().map(|(p, _)| p.media_id);
        let new_mobile = mobile.as_ref().map(|(p, _)| p.media_id);
        files.extend(image);
        files.extend(mobile);

        let mut tx = self.db.begin().await?;
        repos::ads::lock(&mut tx).await?;
        let before = match id {
            Some(id) => Some(
                repos::ads::find(&mut *tx, id)
                    .await?
                    .ok_or(AppError::NotFound("ad"))?,
            ),
            None if repos::ads::count(&mut *tx).await? >= MAX_ADS => {
                return Err(AppError::Conflict(format!(
                    "at most {MAX_ADS} ads; delete old ones"
                )))
            }
            None => None,
        };
        let genre_ids = dedup(&input.genre_ids);
        let mut positions = input.positions;
        positions.sort_by_key(|p| AdPosition::ALL.iter().position(|a| a == p));
        positions.dedup();
        let ad = Ad {
            id: id.unwrap_or_else(domain::new_id),
            advertiser: input.advertiser.trim().into(),
            category: input.category,
            alt_text: input.alt_text.trim().into(),
            link_url: input.link_url.trim().into(),
            image_id: new_image
                .or(before.as_ref().map(|a| a.image_id))
                .ok_or_else(|| AppError::validation("image", "required"))?,
            mobile_image_id: new_mobile.or(before
                .as_ref()
                .and_then(|a| a.mobile_image_id)
                .filter(|_| !input.remove_mobile_image)),
            positions,
            genre_ids,
            weight: input.weight,
            is_paused: before.as_ref().is_some_and(|a| a.is_paused),
            starts_at: input
                .starts_at
                .or(before.as_ref().map(|a| a.starts_at))
                .unwrap_or_else(Utc::now),
            ends_at: input.ends_at,
            views: before.as_ref().map_or(0, |a| a.views),
            clicks: before.as_ref().map_or(0, |a| a.clicks),
        };
        ad.validate()?;
        if repos::ads::count_genres(&mut *tx, &ad.genre_ids).await? != ad.genre_ids.len() as i64 {
            return Err(AppError::validation("genreIds", "unknown genre"));
        }

        self.store_all(&mut files).await?;
        let saved: AppResult<()> = async {
            for (p, _) in &files {
                repos::content::insert_media(&mut *tx, &self.new_media(actor, MediaKind::Other, p))
                    .await?;
            }
            repos::ads::upsert(&mut *tx, &ad).await?;
            if let Some(b) = &before {
                let old: Vec<Uuid> = [Some(b.image_id), b.mobile_image_id]
                    .into_iter()
                    .flatten()
                    .filter(|i| *i != ad.image_id && Some(*i) != ad.mobile_image_id)
                    .collect();
                repos::works::soft_delete_media(&mut *tx, &old).await?;
            }
            let after = json!(ad);
            let (action, changes) = match &before {
                Some(b) => ("ad.updated", diff(&json!(b), &after)),
                None => (
                    "ad.created",
                    json!({ "after": after, "confirmedAllowed": true }),
                ),
            };
            audit::record(&mut *tx, actor, action, "ad", Some(ad.id), changes).await?;
            tx.commit().await?;
            Ok(())
        }
        .await;
        if let Err(e) = saved {
            let keys: Vec<String> = files.into_iter().map(|(p, _)| p.key).collect();
            self.delete_objects(&keys).await;
            return Err(e);
        }
        Ok(ad)
    }

    pub async fn set_ad_paused(&self, actor: &Actor, id: Uuid, paused: bool) -> AppResult<Ad> {
        actor.require(Permission::AdsManage)?;
        let mut tx = self.db.begin().await?;
        repos::ads::lock(&mut tx).await?;
        let mut ad = repos::ads::find(&mut *tx, id)
            .await?
            .ok_or(AppError::NotFound("ad"))?;
        if ad.is_paused != paused {
            ad.is_paused = paused;
            repos::ads::upsert(&mut *tx, &ad).await?;
            let action = if paused { "ad.paused" } else { "ad.resumed" };
            audit::record(&mut *tx, actor, action, "ad", Some(id), json!({})).await?;
        }
        tx.commit().await?;
        Ok(ad)
    }

    pub async fn delete_ad(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(Permission::AdsManage)?;
        let mut tx = self.db.begin().await?;
        repos::ads::lock(&mut tx).await?;
        let ad = repos::ads::find(&mut *tx, id)
            .await?
            .ok_or(AppError::NotFound("ad"))?;
        repos::ads::delete(&mut *tx, id).await?;
        let images: Vec<Uuid> = [Some(ad.image_id), ad.mobile_image_id]
            .into_iter()
            .flatten()
            .collect();
        repos::works::soft_delete_media(&mut *tx, &images).await?;
        audit::record(
            &mut *tx,
            actor,
            "ad.deleted",
            "ad",
            Some(id),
            json!({ "before": ad }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
