use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

text_enum! {
    /// What a notice is about.
    pub enum NotificationKind {
        /// A chapter of a work the reader follows was published.
        NewChapter => "new_chapter",
        /// A problem the reader reported in the chapter was resolved.
        ReportResolved => "report_resolved",
        /// What a moderator decided about a list of the reader.
        ListApproved => "list_approved",
        ListRefused => "list_refused",
        ListHidden => "list_hidden",
        ListRestored => "list_restored",
    }
}

/// A notice for one reader, about a chapter or a list.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Notification {
    pub id: Uuid,
    pub kind: NotificationKind,
    pub user_id: Uuid,
    pub work_id: Option<Uuid>,
    pub chapter_id: Option<Uuid>,
    pub list_id: Option<Uuid>,
    pub created_at: Timestamp,
    pub read_at: Option<Timestamp>,
}
