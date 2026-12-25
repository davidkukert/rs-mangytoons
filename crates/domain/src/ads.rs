//! Ads sold by the site itself.

use serde::Serialize;
use uuid::Uuid;

use crate::{
    error::Validator, showcase::is_safe_link, validation::validate_len, DomainError, Timestamp,
};

pub const MAX_ADS: i64 = 200;
pub const MAX_GENRES: usize = 20;
/// Readers download it on every page: small, and sent as it came.
pub const MAX_IMAGE_BYTES: usize = 500 * 1024;

text_enum! {
    /// Where an ad may be. Never between the pages of a chapter.
    pub enum AdPosition {
        Home => "home",
        Catalog => "catalog",
        Work => "work",
        ChapterEnd => "chapter_end",
    }
}

text_enum! {
    /// What is advertised. Betting, alcohol, tobacco and adult content are
    /// forbidden, so they aren't here.
    pub enum AdCategory {
        Books => "books",
        Games => "games",
        Events => "events",
        Education => "education",
        Technology => "technology",
        Fashion => "fashion",
        Food => "food",
        Services => "services",
        Causes => "causes",
        Other => "other",
    }
}

text_enum! {
    /// Which ads a place has.
    pub enum AdSource {
        Own => "own",
        Network => "network",
        /// The network only when there is no own ad.
        OwnFirst => "own_first",
    }
}

impl AdPosition {
    /// Reading is free of code from others, up to the end of the chapter.
    pub fn takes_network(self) -> bool {
        self != Self::ChapterEnd
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AdPlace {
    pub position: AdPosition,
    pub source: AdSource,
    /// The ad unit in the network.
    pub slot: Option<String>,
}

/// Google AdSense: its code runs in the page itself.
#[derive(Debug, Clone, Serialize)]
pub struct AdNetwork {
    pub enabled: bool,
    /// Code of the account, `ca-pub-` and 16 digits.
    pub client: Option<String>,
    pub places: Vec<AdPlace>,
}

impl AdNetwork {
    pub fn validate(&self) -> Result<(), DomainError> {
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        let mut v = Validator::new();
        v.check(
            self.client.as_deref().map_or(!self.enabled, |c| {
                c.strip_prefix("ca-pub-")
                    .is_some_and(|n| n.len() == 16 && digits(n))
            }),
            "client",
            "must be ca-pub- and 16 digits",
        );
        for (i, p) in self.places.iter().enumerate() {
            v.check(
                p.source == AdSource::Own || p.position.takes_network(),
                "places",
                "the end of the chapter only has own ads",
            );
            v.check(
                !self.places[..i].iter().any(|o| o.position == p.position),
                "places",
                "each place only once",
            );
            v.check(
                p.slot.as_deref().map_or(p.source == AdSource::Own, |s| {
                    (6..=20).contains(&s.len()) && digits(s)
                }),
                "slot",
                "must be the number of the ad unit",
            );
        }
        v.finish()
    }
}

/// Adsterra: only banners, in a frame that can't reach the page. So it may also
/// be at the end of a chapter and in the app.
#[derive(Debug, Clone, Serialize)]
pub struct Adsterra {
    pub site: bool,
    pub app: bool,
    pub places: Vec<BannerPlace>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BannerPlace {
    pub position: AdPosition,
    pub source: AdSource,
    pub phone_key: Option<String>,
    /// 300x250 instead of 320x50.
    pub phone_tall: bool,
    /// 728x90, for wide screens; without it, they get the other one.
    pub wide_key: Option<String>,
}

impl Adsterra {
    pub fn validate(&self) -> Result<(), DomainError> {
        let key = |k: &Option<String>| {
            k.as_deref().is_none_or(|k| {
                k.len() == 32 && k.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            })
        };
        let mut v = Validator::new();
        for (i, p) in self.places.iter().enumerate() {
            v.check(
                !self.places[..i].iter().any(|o| o.position == p.position),
                "places",
                "each place only once",
            );
            v.check(
                key(&p.phone_key) && (p.source == AdSource::Own || p.phone_key.is_some()),
                "phoneKey",
                "must be the key of the banner",
            );
            v.check(key(&p.wide_key), "wideKey", "must be the key of the banner");
        }
        v.finish()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Ad {
    pub id: Uuid,
    pub advertiser: String,
    pub category: AdCategory,
    pub alt_text: String,
    pub link_url: String,
    pub image_id: Uuid,
    /// Without it, phones get the other one.
    pub mobile_image_id: Option<Uuid>,
    pub positions: Vec<AdPosition>,
    /// On pages of a work, only in works of these genres; empty: any.
    pub genre_ids: Vec<Uuid>,
    /// How often it comes up next to the others, 1 to 10.
    pub weight: i32,
    pub is_paused: bool,
    pub starts_at: Timestamp,
    /// Without an end, it stays until someone pauses it.
    pub ends_at: Option<Timestamp>,
    /// Since it was created.
    #[serde(skip)]
    pub views: i64,
    #[serde(skip)]
    pub clicks: i64,
}

impl Ad {
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut v = Validator::new();
        v.add(validate_len("advertiser", &self.advertiser, 1, 80));
        v.add(validate_len("altText", &self.alt_text, 1, 200));
        v.check(
            is_safe_link(&self.link_url),
            "linkUrl",
            "must be a path of the site (/catalogo) or an https:// address",
        );
        v.check(
            !self.positions.is_empty(),
            "positions",
            "choose at least one",
        );
        v.check(
            self.genre_ids.len() <= MAX_GENRES,
            "genreIds",
            "at most 20 genres",
        );
        v.check(
            (1..=10).contains(&self.weight),
            "weight",
            "must be between 1 and 10",
        );
        v.check(
            self.ends_at.is_none_or(|end| end > self.starts_at),
            "endsAt",
            "must be after the start",
        );
        v.finish()
    }
}

/// Wide enough to look sharp, and never so tall that it takes over the page.
pub fn check_image(mobile: bool, width: u32, height: u32) -> Result<(), DomainError> {
    let (field, min_width, min_ratio, message) = if mobile {
        (
            "mobileImage",
            300,
            1,
            "must be at least 300 px wide, from square to 10 times wider than tall",
        )
    } else {
        (
            "image",
            600,
            2,
            "must be at least 600 px wide, and 2 to 10 times wider than tall",
        )
    };
    let ok = width >= min_width && width >= height * min_ratio && width <= height * 10;
    let mut v = Validator::new();
    v.check(ok, field, message).finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_banner_sizes_fit() {
        for (w, h) in [(728, 90), (970, 250), (1456, 180), (600, 300)] {
            assert!(check_image(false, w, h).is_ok(), "{w}x{h}");
        }
        for (w, h) in [(320, 50), (320, 100), (300, 250), (640, 640)] {
            assert!(check_image(true, w, h).is_ok(), "{w}x{h}");
        }
        for (w, h) in [(599, 200), (600, 301), (2000, 100)] {
            assert!(check_image(false, w, h).is_err(), "{w}x{h}");
        }
        for (w, h) in [(299, 100), (300, 600)] {
            assert!(check_image(true, w, h).is_err(), "{w}x{h}");
        }
    }
}
