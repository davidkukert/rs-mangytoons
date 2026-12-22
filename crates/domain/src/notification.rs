use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

/// Tells a reader that a chapter of a work they follow was published.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Notification {
    pub id: Uuid,
    pub user_id: Uuid,
    pub work_id: Uuid,
    pub chapter_id: Uuid,
    pub created_at: Timestamp,
    pub read_at: Option<Timestamp>,
}
