//! Problems in chapters reported by readers.

use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

pub const MAX_DETAILS: usize = 500;

text_enum! {
    pub enum ReportKind {
        MissingPage => "missing_page",
        WrongOrder => "wrong_order",
        Unreadable => "unreadable",
        Other => "other",
    }
}

text_enum! {
    pub enum ReportStatus {
        Open => "open",
        Resolved => "resolved",
        Rejected => "rejected",
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Report {
    pub id: Uuid,
    /// `None` when the account was removed.
    pub user_id: Option<Uuid>,
    pub work_id: Uuid,
    pub chapter_id: Uuid,
    pub kind: ReportKind,
    /// `None`: the whole chapter.
    pub page_number: Option<i32>,
    pub details: String,
    pub status: ReportStatus,
    pub created_at: Timestamp,
    pub closed_at: Option<Timestamp>,
}
