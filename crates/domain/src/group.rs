//! Groups that translate chapters (scanlators).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{error::Validator, validation::*, DomainError, Timestamp};

pub const MAX_LINKS: usize = 6;
/// Groups credited for one chapter.
pub const MAX_CREDITS: usize = 5;
/// People of a group, with the ones invited.
pub const MAX_MEMBERS: usize = 60;
const MAX_URL: usize = 300;

text_enum! {
    pub enum GroupStatus {
        Active => "active",
        /// Nobody sees it, and its people can't work.
        Suspended => "suspended",
        /// Its page stays; nobody works in it anymore.
        Closed => "closed",
    }
}

/// What whoever sends a chapter for a group declares.
pub const DECLARATION: &str = "Declaro que o grupo tem autorização do titular dos direitos \
para traduzir e publicar este conteúdo neste site.";

text_enum! {
    /// What the team of the site said of a chapter sent by a group.
    pub enum ReviewState {
        Waiting => "waiting",
        Approved => "approved",
        Returned => "returned",
    }
}

text_enum! {
    pub enum SuggestionStatus {
        Waiting => "waiting",
        Accepted => "accepted",
        Refused => "refused",
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct ChapterReview {
    pub chapter_id: Uuid,
    pub group_id: Uuid,
    pub state: ReviewState,
    pub note: String,
    /// When the group wants it out.
    pub publish_at: Option<Timestamp>,
    pub submitted_by: Option<Uuid>,
    pub submitted_at: Timestamp,
    pub decided_at: Option<Timestamp>,
}

text_enum! {
    /// Why someone reported a group.
    pub enum GroupReason {
        Link => "link",
        Impersonation => "impersonation",
        Content => "content",
        Other => "other",
    }
}

/// Someone asks for a group of theirs in the site.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct GroupRequest {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub link: String,
    pub note: String,
    pub status: SuggestionStatus,
    pub answer: String,
    pub created_at: Timestamp,
}

/// A work a group would like to translate.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct WorkSuggestion {
    pub id: Uuid,
    pub group_id: Uuid,
    pub title: String,
    pub link: String,
    pub note: String,
    pub status: SuggestionStatus,
    pub answer: String,
    pub work_id: Option<Uuid>,
    pub created_at: Timestamp,
    pub decided_at: Option<Timestamp>,
}

text_enum! {
    pub enum GroupRole {
        /// Also takes care of the people and the page of the group.
        Leader => "leader",
        Member => "member",
    }
}

/// What a person can do in a group now: only while the group is active and,
/// for a leader, with the second step of the sign-in on.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Seat {
    pub group_id: Uuid,
    pub role: GroupRole,
    /// What the group translates.
    pub works: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct ScanGroup {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub description: String,
    #[cfg_attr(feature = "sqlx", sqlx(json))]
    pub links: Vec<GroupLink>,
    /// Where people give to the group, outside of the site.
    pub donation_url: String,
    pub status: GroupStatus,
    pub status_note: String,
    pub logo_media_id: Option<Uuid>,
    /// Publishes without a review.
    pub trusted: bool,
    pub max_bytes: i64,
    pub max_chapters_day: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ScanGroup {
    pub fn is_public(&self) -> bool {
        self.status != GroupStatus::Suspended
    }
}

/// What can be written about a group.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GroupDraft {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub links: Vec<GroupLink>,
    pub donation_url: String,
}

/// An address people can open safely: https, with a real host and nothing hidden in it.
pub fn is_public_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    url.chars().count() <= MAX_URL
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "\"'<>\\`".contains(c))
        && host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        // no user, no port: `https://known.com@other.com` is not known.com
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

impl GroupDraft {
    pub fn of(g: &ScanGroup) -> Self {
        Self {
            slug: g.slug.clone(),
            name: g.name.clone(),
            description: g.description.clone(),
            links: g.links.clone(),
            donation_url: g.donation_url.clone(),
        }
    }

    pub fn normalize_and_validate(&mut self) -> Result<(), DomainError> {
        self.name = self.name.split_whitespace().collect::<Vec<_>>().join(" ");
        self.description = self.description.replace("\r\n", "\n").trim().to_string();
        self.donation_url = self.donation_url.trim().to_string();
        self.slug = match self.slug.trim() {
            "" => slugify(&self.name),
            s => s.to_string(),
        };
        for l in &mut self.links {
            l.label = l.label.split_whitespace().collect::<Vec<_>>().join(" ");
            l.url = l.url.trim().to_string();
        }
        self.links
            .retain(|l| !l.label.is_empty() || !l.url.is_empty());
        let mut v = Validator::new();
        v.add(validate_len("name", &self.name, 2, 80))
            .add(validate_slug("slug", &self.slug))
            .add(validate_len("description", &self.description, 0, 2000))
            .check(
                self.donation_url.is_empty() || is_public_url(&self.donation_url),
                "donationUrl",
                "must be an https address",
            )
            .check(self.links.len() <= MAX_LINKS, "links", "too many links");
        for (i, l) in self.links.iter().enumerate() {
            v.add(validate_len(&format!("links.{i}.label"), &l.label, 1, 40))
                .check(
                    is_public_url(&l.url),
                    &format!("links.{i}.url"),
                    "must be an https address",
                );
        }
        v.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_https_addresses() {
        for ok in [
            "https://discord.gg/abc",
            "https://apoia.se/grupo?x=1#y",
            "https://a.b",
        ] {
            assert!(is_public_url(ok), "{ok}");
        }
        for bad in [
            "http://site.com",
            "javascript:alert(1)",
            "https://",
            "https://localhost/x",
            "https://known.com@other.com/",
            "https://site.com:8080/",
            "https://site.com/a b",
            "https://site.com/\"onclick",
            "//site.com",
        ] {
            assert!(!is_public_url(bad), "{bad}");
        }
    }

    #[test]
    fn a_draft_is_tidied() {
        let mut d = GroupDraft {
            name: "  Lua   Cheia Scans ".into(),
            links: vec![
                GroupLink {
                    label: " Discord ".into(),
                    url: " https://discord.gg/x ".into(),
                },
                GroupLink {
                    label: String::new(),
                    url: " ".into(),
                },
            ],
            ..Default::default()
        };
        d.normalize_and_validate().unwrap();
        assert_eq!(
            (d.slug.as_str(), d.name.as_str()),
            ("lua-cheia-scans", "Lua Cheia Scans")
        );
        assert_eq!(
            d.links,
            [GroupLink {
                label: "Discord".into(),
                url: "https://discord.gg/x".into()
            }]
        );
        d.donation_url = "http://x.com".into();
        assert!(d.normalize_and_validate().is_err());
    }
}
