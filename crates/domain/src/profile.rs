//! Public pages of readers.

use serde::Serialize;
use uuid::Uuid;

use crate::{
    reading_list::{moderated_state, ListState},
    Timestamp,
};

pub const MAX_BIO: usize = 300;
pub const MAX_BLOCKS: i64 = 500;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Profile {
    pub id: Uuid,
    pub user_id: Uuid,
    /// Display name of the account.
    pub name: String,
    pub bio: String,
    /// What the person wants; see [`Profile::state`].
    pub is_public: bool,
    pub show_lists: bool,
    pub show_since: bool,
    /// Grows with each change of the name or the bio.
    pub version: i32,
    /// Banned words found in them.
    pub words: Vec<String>,
    pub approved_version: Option<i32>,
    pub refused_at: Option<Timestamp>,
    pub hidden_at: Option<Timestamp>,
    pub queued_at: Option<Timestamp>,
    pub updated_at: Timestamp,
    /// When the account was made.
    pub since: Timestamp,
    pub follower_count: i64,
    /// Anyone can open it now.
    pub listed: bool,
}

impl Profile {
    pub fn state(&self) -> ListState {
        moderated_state(
            self.is_public,
            self.awaits_approval(),
            self.refused_at.is_some(),
            self.hidden_at.is_some(),
        )
    }

    pub fn awaits_approval(&self) -> bool {
        self.is_public && !self.words.is_empty() && self.approved_version != Some(self.version)
    }
}
