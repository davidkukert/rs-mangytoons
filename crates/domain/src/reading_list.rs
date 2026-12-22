//! Lists of works made by readers.

use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

pub const MAX_LISTS: i64 = 50;
pub const MAX_LIST_WORKS: i64 = 200;
pub const MAX_LIST_TITLE: usize = 80;
pub const MAX_LIST_DESCRIPTION: usize = 500;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct ReadingList {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub description: String,
    /// What the owner wants; see [`ReadingList::state`].
    pub is_public: bool,
    /// Grows with each change of the texts.
    pub version: i32,
    /// Banned words found in the texts.
    pub words: Vec<String>,
    /// The texts a moderator accepted.
    pub approved_version: Option<i32>,
    pub refused_at: Option<Timestamp>,
    pub hidden_at: Option<Timestamp>,
    pub queued_at: Option<Timestamp>,
    /// First time it was made public.
    pub published_at: Option<Timestamp>,
    pub like_count: i32,
    /// Anyone can open it now: public, accepted, of an active account and
    /// with public lists on in the site.
    pub listed: bool,
    pub created_at: Timestamp,
    /// Also moves when its works change.
    pub updated_at: Timestamp,
}

/// How a list is, for its owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListState {
    Private,
    Public,
    /// Waits for a moderator, out of sight.
    InReview,
    /// A moderator did not accept it; changing it and publishing again is fine.
    Refused,
    /// Taken down by a moderator.
    Hidden,
}

/// What a moderator decides about a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListDecision {
    /// It is fine: published, or kept when it was only reported.
    Approve,
    /// Back to private; only while it waits for approval.
    Refuse,
    Hide,
    Restore,
}

impl ReadingList {
    pub fn awaits_approval(&self) -> bool {
        self.is_public && !self.words.is_empty() && self.approved_version != Some(self.version)
    }

    pub fn state(&self) -> ListState {
        if self.hidden_at.is_some() {
            ListState::Hidden
        } else if self.awaits_approval() {
            ListState::InReview
        } else if self.is_public {
            ListState::Public
        } else if self.refused_at.is_some() {
            ListState::Refused
        } else {
            ListState::Private
        }
    }
}
