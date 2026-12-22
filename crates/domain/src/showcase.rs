//! Highlights, collections and notices of the reader's home page.

use serde::Serialize;
use uuid::Uuid;

use crate::{error::Validator, validation::validate_len, DomainError, Timestamp};

pub const MAX_FEATURED: usize = 10;
pub const MAX_COLLECTIONS: i64 = 50;
pub const MAX_COLLECTION_WORKS: usize = 100;
pub const MAX_ANNOUNCEMENTS: i64 = 100;

/// A hand-picked, ordered list of works.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Collection {
    pub id: Uuid,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub is_published: bool,
    /// Who made the list it was copied from.
    pub credit_user_id: Option<Uuid>,
    #[serde(skip)]
    pub created_at: Timestamp,
    #[serde(skip)]
    pub updated_at: Timestamp,
}

text_enum! {
    /// Emphasis of a notice.
    pub enum AnnouncementTone {
        Info => "info",
        Warning => "warning",
    }
}

/// A notice shown to every reader between two dates.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Announcement {
    pub id: Uuid,
    pub message: String,
    pub tone: AnnouncementTone,
    pub link_url: Option<String>,
    pub link_label: Option<String>,
    pub starts_at: Timestamp,
    /// Without an end, it stays until someone ends it.
    pub ends_at: Option<Timestamp>,
    #[serde(skip)]
    pub created_at: Timestamp,
    #[serde(skip)]
    pub updated_at: Timestamp,
}

impl Announcement {
    pub fn is_active(&self, now: Timestamp) -> bool {
        self.starts_at <= now && self.ends_at.is_none_or(|end| end > now)
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        let mut v = Validator::new();
        v.add(validate_len("message", &self.message, 1, 300));
        if let Some(url) = &self.link_url {
            v.check(
                is_safe_link(url),
                "linkUrl",
                "must be a path of the site (/catalogo) or an https:// address",
            );
            v.add(validate_len(
                "linkLabel",
                self.link_label.as_deref().unwrap_or_default(),
                1,
                40,
            ));
        }
        v.check(
            self.ends_at.is_none_or(|end| end > self.starts_at),
            "endsAt",
            "must be after the start",
        );
        v.finish()
    }
}

/// A path inside the site, or an https address. Anything a browser could read
/// as another scheme or host (`javascript:`, `//host`, `/\host`) is refused.
pub fn is_safe_link(url: &str) -> bool {
    if url.len() > 500 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    match url.strip_prefix("https://") {
        Some(rest) => rest.starts_with(|c: char| c.is_alphanumeric()),
        None => url.starts_with('/') && !url[1..].starts_with(['/', '\\']),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};

    #[test]
    fn only_safe_links() {
        for ok in ["/catalogo?ordem=POPULAR", "/", "https://example.com/x"] {
            assert!(is_safe_link(ok), "{ok}");
        }
        for bad in [
            "",
            "javascript:alert(1)",
            "//evil.example",
            "/\\evil.example",
            "http://example.com",
            "https://",
            "https:///x",
            "/a b",
            "/\t/evil.example",
            "catalogo",
        ] {
            assert!(!is_safe_link(bad), "{bad}");
        }
    }

    #[test]
    fn active_between_start_and_end() {
        let now = Utc::now();
        let mut a = Announcement {
            id: Uuid::nil(),
            message: "Oi".into(),
            tone: AnnouncementTone::Info,
            link_url: None,
            link_label: None,
            starts_at: now,
            ends_at: None,
            created_at: now,
            updated_at: now,
        };
        assert!(a.is_active(now) && a.validate().is_ok());
        assert!(!a.is_active(now - Duration::seconds(1)));
        a.ends_at = Some(now + Duration::hours(1));
        assert!(!a.is_active(now + Duration::hours(1)));
        a.ends_at = Some(now);
        assert!(a.validate().is_err());
        a.ends_at = None;
        a.link_url = Some("/catalogo".into());
        assert!(a.validate().is_err(), "a link needs a label");
    }
}
