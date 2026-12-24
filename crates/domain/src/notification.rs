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
        /// Someone answered a comment of the reader.
        CommentReply => "comment_reply",
        /// Someone the reader follows published a list.
        NewList => "new_list",
        /// What a moderator decided about the reader's page.
        ProfileApproved => "profile_approved",
        ProfileRefused => "profile_refused",
        ProfileHidden => "profile_hidden",
        ProfileRestored => "profile_restored",
        /// The paid access is about to end.
        AccessEnding => "access_ending",
        /// A group asks the person to join it.
        GroupInvite => "group_invite",
        /// What the team of the site decided about a chapter of their group.
        GroupApproved => "group_approved",
        GroupReturned => "group_returned",
        /// About a work their group suggested.
        GroupWorkAccepted => "group_work_accepted",
        GroupWorkRefused => "group_work_refused",
        /// Something of their group is off the air for copyright.
        GroupTakenDown => "group_taken_down",
        /// About the group the person asked for.
        GroupCreated => "group_created",
        GroupRefused => "group_refused",
    }
}

text_enum! {
    /// What a person can turn on and off.
    pub enum NotificationTopic {
        NewChapter => "new_chapter",
        CommentReply => "comment_reply",
        NewList => "new_list",
        AccessEnding => "access_ending",
    }
}

text_enum! {
    /// Where a notice arrives.
    pub enum NotificationChannel {
        Bell => "bell",
        /// A message to the browser, even with the site closed.
        Push => "push",
        /// The daily digest.
        Email => "email",
    }
}

text_enum! {
    /// What happened to something sent by push or e-mail.
    pub enum DeliveryStatus {
        /// In the queue, perhaps for another attempt.
        Pending => "pending",
        Sent => "sent",
        Failed => "failed",
    }
}

impl NotificationChannel {
    /// Without a choice, only the bell rings.
    pub fn default_enabled(self) -> bool {
        self == Self::Bell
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
    /// The answered comment.
    pub thread_id: Option<Uuid>,
    /// Who caused it.
    pub actor_id: Option<Uuid>,
    pub group_id: Option<Uuid>,
    /// About a group: the work or chapter, and what was said of it.
    pub subject: String,
    pub note: String,
    pub created_at: Timestamp,
    pub read_at: Option<Timestamp>,
}
