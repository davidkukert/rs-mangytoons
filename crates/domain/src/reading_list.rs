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
    pub created_at: Timestamp,
    /// Also moves when its works change.
    pub updated_at: Timestamp,
}
