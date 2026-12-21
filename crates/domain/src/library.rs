use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

text_enum! {
    pub enum LibraryStatus {
        Reading => "reading",
        PlanToRead => "plan_to_read",
        Completed => "completed",
        OnHold => "on_hold",
        Dropped => "dropped",
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct LibraryEntry {
    pub user_id: Uuid,
    pub work_id: Uuid,
    pub status: LibraryStatus,
    pub added_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Favorite {
    pub user_id: Uuid,
    pub work_id: Uuid,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct ReadingProgress {
    pub user_id: Uuid,
    pub work_id: Uuid,
    pub chapter_id: Uuid,
    pub page_number: i32,
    pub completed: bool,
    pub client_updated_at: Timestamp,
    pub device_id: Option<String>,
    pub version: i64,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct HistoryEntry {
    pub user_id: Uuid,
    pub chapter_id: Uuid,
    pub work_id: Uuid,
    pub page_number: i32,
    pub completed: bool,
    pub first_read_at: Timestamp,
    pub last_read_at: Timestamp,
}

/// Decides whether an incoming progress update should replace the stored one.
///
/// Conflict policy: the update with the most recent *client* timestamp wins
/// ("last writer wins"). Re-sending an identical update is a no-op, which
/// makes the mutation idempotent.
pub fn should_apply_progress(
    stored: Option<&ReadingProgress>,
    incoming_client_at: Timestamp,
    incoming_chapter: Uuid,
    incoming_page: i32,
    incoming_completed: bool,
) -> bool {
    match stored {
        None => true,
        Some(p) => {
            let same = p.chapter_id == incoming_chapter
                && p.page_number == incoming_page
                && p.completed == incoming_completed;
            if same {
                return false;
            }
            incoming_client_at >= p.client_updated_at
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};

    fn progress(page: i32, at: Timestamp) -> ReadingProgress {
        ReadingProgress {
            user_id: Uuid::nil(),
            work_id: Uuid::nil(),
            chapter_id: Uuid::nil(),
            page_number: page,
            completed: false,
            client_updated_at: at,
            device_id: None,
            version: 1,
            updated_at: at,
        }
    }

    #[test]
    fn progress_conflict_policy() {
        let now = Utc::now();
        let stored = progress(5, now);
        // identical update is a no-op (idempotent)
        assert!(!should_apply_progress(
            Some(&stored),
            now,
            Uuid::nil(),
            5,
            false
        ));
        // newer update wins
        assert!(should_apply_progress(
            Some(&stored),
            now + Duration::seconds(1),
            Uuid::nil(),
            6,
            false
        ));
        // stale update from another device is ignored
        assert!(!should_apply_progress(
            Some(&stored),
            now - Duration::seconds(10),
            Uuid::nil(),
            2,
            false
        ));
        assert!(should_apply_progress(None, now, Uuid::nil(), 1, false));
    }
}
