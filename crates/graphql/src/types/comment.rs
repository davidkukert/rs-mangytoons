use application::comments::{CommentView, Suspension};
use async_graphql::{Context, Enum, Object, SimpleObject, ID};
use uuid::Uuid;

use super::{enums::CommentReason, profile::open_profile};
use crate::error::GqlResult;
use crate::scalars::{id_of, DateTime};

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum CommentState {
    Visible,
    /// Hidden by a moderator; only its author still reads it.
    Hidden,
    Deleted,
}

/// A comment on a chapter or a public list. Hidden and deleted ones only appear while they
/// hold replies, without text and author.
pub struct CommentNode {
    pub view: CommentView,
    pub viewer: Option<Uuid>,
}

impl CommentNode {
    fn mine(&self) -> bool {
        self.viewer.is_some() && self.view.comment.user_id == self.viewer
    }
    fn readable(&self) -> bool {
        let c = &self.view.comment;
        c.deleted_at.is_none() && (c.hidden_at.is_none() || self.mine())
    }
}

#[Object(name = "Comment")]
impl CommentNode {
    async fn id(&self) -> ID {
        id_of(self.view.comment.id)
    }
    async fn state(&self) -> CommentState {
        let c = &self.view.comment;
        if c.deleted_at.is_some() {
            CommentState::Deleted
        } else if c.hidden_at.is_some() {
            CommentState::Hidden
        } else {
            CommentState::Visible
        }
    }
    /// Plain text, never HTML. `null` when hidden or deleted.
    async fn body(&self) -> Option<&str> {
        self.readable().then_some(self.view.comment.body.as_str())
    }
    /// Display name. `null` also when the account was removed.
    async fn author(&self) -> Option<&str> {
        self.view.author.as_deref().filter(|_| self.readable())
    }
    /// The text should be covered until the reader asks for it.
    async fn spoiler(&self) -> bool {
        self.view.comment.spoiler
    }
    async fn created_at(&self) -> DateTime {
        self.view.comment.created_at
    }
    async fn edited_at(&self) -> Option<DateTime> {
        self.view.comment.edited_at
    }
    async fn reply_count(&self) -> i64 {
        self.view.reply_count
    }
    /// Written by the viewer.
    #[graphql(name = "mine")]
    async fn is_mine(&self) -> bool {
        self.mine()
    }
    /// Page of the author, while it is public.
    async fn author_profile_id(&self, ctx: &Context<'_>) -> GqlResult<Option<ID>> {
        match self.view.comment.user_id.filter(|_| self.readable()) {
            Some(user) => open_profile(ctx, user).await,
            None => Ok(None),
        }
    }
    /// The viewer blocked its author: keep the text covered.
    async fn blocked(&self) -> bool {
        self.view.blocked
    }
    /// The viewer already reported it.
    async fn reported(&self) -> bool {
        self.view.reported
    }
}

/// The comments section of a chapter or list for the current viewer.
#[derive(SimpleObject)]
#[graphql(name = "CommentSpace")]
pub struct CommentSpaceNode {
    /// Off in the site, in the work or in the list: show nothing.
    pub enabled: bool,
    /// Visible comments, replies included.
    pub count: i64,
    /// Set while the viewer cannot comment.
    pub suspension: Option<OwnSuspension>,
}

#[derive(SimpleObject)]
pub struct OwnSuspension {
    /// `null`: until a moderator lifts it.
    pub until: Option<DateTime>,
}

/// Decision about a comment.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::comment::Moderation")]
pub enum ModerationAction {
    /// It is fine: leaves the queue.
    Keep,
    /// Fine, but covered as a spoiler.
    MarkSpoiler,
    /// Out of sight; can be restored.
    Hide,
    Restore,
    /// Erases the text for good.
    Delete,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum CommentQueueStatus {
    /// Reported, or with banned words.
    Pending,
    Hidden,
}

#[derive(SimpleObject)]
pub struct CommentReasonCount {
    pub reason: CommentReason,
    pub count: i64,
}

/// A comment as moderators see it.
#[derive(SimpleObject)]
pub struct ModeratedComment {
    pub id: ID,
    /// Send it back with the decision.
    pub version: i32,
    pub body: String,
    pub spoiler: bool,
    pub hidden: bool,
    pub is_reply: bool,
    pub created_at: DateTime,
    pub edited_at: Option<DateTime>,
    /// Banned words found in the text, as written in the list.
    pub words: Vec<String>,
    /// Open reports, by reason.
    pub reports: Vec<CommentReasonCount>,
    /// `null` when the account was removed.
    pub author: Option<CommentAuthor>,
    /// The chapter and its work, or the list.
    pub chapter_id: Option<ID>,
    pub chapter_display_number: Option<String>,
    pub chapter_title: Option<String>,
    pub work_id: Option<ID>,
    pub work_title: Option<String>,
    /// Comments are on in the work.
    pub work_comments_enabled: Option<bool>,
    pub list_id: Option<ID>,
    pub list_title: Option<String>,
}

#[derive(SimpleObject)]
pub struct CommentlessWork {
    pub id: ID,
    pub title: String,
}

#[derive(SimpleObject)]
pub struct CommentAuthor {
    pub id: ID,
    pub display_name: String,
    pub username: String,
    /// Cannot comment now.
    pub suspended: bool,
}

#[derive(SimpleObject)]
pub struct CommentSuspension {
    pub user_id: ID,
    pub display_name: String,
    pub username: String,
    /// `null`: until someone lifts it.
    pub until: Option<DateTime>,
    pub reason: String,
    pub created_at: DateTime,
}

impl From<Suspension> for CommentSuspension {
    fn from(s: Suspension) -> Self {
        Self {
            user_id: id_of(s.user_id),
            display_name: s.display_name,
            username: s.username,
            until: s.until,
            reason: s.reason,
            created_at: s.created_at,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "CommentSettings")]
pub struct CommentSettingsNode {
    /// Comments in the whole site.
    pub enabled: bool,
    pub banned_words: Vec<String>,
    /// Who cannot comment now (the latest 200).
    pub suspensions: Vec<CommentSuspension>,
    /// Works whose comments are off (up to 200), by title.
    pub disabled_works: Vec<CommentlessWork>,
}
