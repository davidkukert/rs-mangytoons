//! Comments on chapters and public lists: conversation, reports and moderation.

use std::collections::HashMap;

use chrono::{Duration, Utc};
use domain::{
    comment::{
        clean_comment, find_banned, fold_words, Comment, CommentPlace, CommentReason, Moderation,
        MAX_BANNED_WORD, MAX_COMMENT,
    },
    validation::validate_len,
    Permission,
};
pub use infrastructure::repos::comments::{CommentView, QueuedComment, Suspension};
use infrastructure::repos::{self, comments::NewComment};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

pub struct CommentInput {
    pub place: CommentPlace,
    pub parent_id: Option<Uuid>,
    pub body: String,
    pub spoiler: bool,
}

/// A place the actor can see, as far as comments go.
struct Venue {
    /// Comments are on in the site and in the work or list.
    open: bool,
    work: Option<Uuid>,
    /// Who made the list.
    owner: Option<Uuid>,
}

/// The comments section of a chapter or list for the current viewer.
pub struct CommentSpace {
    /// Comments are on, in the site and in the work or list.
    pub enabled: bool,
    pub count: i64,
    /// Set while the viewer cannot comment.
    pub suspension: Option<Suspension>,
}

pub struct CommentSettings {
    pub enabled: bool,
    pub banned_words: Vec<String>,
    pub suspensions: Vec<Suspension>,
    /// `(id, title)` of the works whose comments are off.
    pub disabled_works: Vec<(Uuid, String)>,
}

const MAX_BANNED_WORDS: usize = 500;
const MAX_SUSPENSION_DAYS: i32 = 365;
const SUSPENSIONS_LISTED: i64 = 200;

fn valid_body(body: &str) -> AppResult<String> {
    let body = clean_comment(body);
    validate_len("body", &body, 1, MAX_COMMENT)?;
    Ok(body)
}

fn view_cursor(v: &CommentView) -> String {
    encode_cursor(&TimeCursor(v.comment.created_at, v.comment.id))
}

impl App {
    /// `NOT_FOUND` when the actor can't see the chapter or list.
    async fn venue(&self, actor: &Actor, place: CommentPlace) -> AppResult<Venue> {
        let site = repos::comments::site_enabled(&self.db).await?;
        match place {
            CommentPlace::Chapter(id) => {
                let chapter = self
                    .get_chapter(actor, id)
                    .await?
                    .ok_or(AppError::NotFound("chapter"))?;
                let work = repos::comments::work_enabled(&self.db, chapter.work_id).await?;
                Ok(Venue {
                    open: site && work.unwrap_or(false),
                    work: Some(chapter.work_id),
                    owner: None,
                })
            }
            CommentPlace::List(id) => {
                let list = self
                    .reading_list(actor, id)
                    .await?
                    .ok_or(AppError::NotFound("list"))?;
                Ok(Venue {
                    open: site && list.listed && list.comments_enabled,
                    work: None,
                    owner: Some(list.user_id),
                })
            }
        }
    }

    async fn venue_of(&self, actor: &Actor, c: &Comment) -> AppResult<Venue> {
        let place = c.place().ok_or(AppError::NotFound("comment"))?;
        self.venue(actor, place).await
    }

    /// Who may write here now.
    async fn require_commenter(&self, actor: &Actor, venue: &Venue) -> AppResult<Uuid> {
        let user = actor.require_user()?;
        if !venue.open {
            return Err(AppError::Conflict("comments are off here".into()));
        }
        if repos::comments::suspension(&self.db, user).await?.is_some() {
            return Err(AppError::Forbidden);
        }
        if let Some(owner) = venue.owner {
            if repos::profiles::is_blocked(&self.db, owner, user).await? {
                return Err(AppError::Forbidden);
            }
        }
        Ok(user)
    }

    pub async fn comment_space(
        &self,
        actor: &Actor,
        place: CommentPlace,
    ) -> AppResult<CommentSpace> {
        let enabled = self.venue(actor, place).await?.open;
        let count = if enabled {
            repos::comments::count(&self.db, place).await?.1
        } else {
            0
        };
        let suspension = match actor.user_id {
            Some(u) => repos::comments::suspension(&self.db, u).await?,
            None => None,
        };
        Ok(CommentSpace {
            enabled,
            count,
            suspension,
        })
    }

    /// Comments of a chapter or list, newest first; empty while they are off.
    pub async fn comments_at(
        &self,
        actor: &Actor,
        place: CommentPlace,
        page: PageRequest,
    ) -> AppResult<Page<CommentView>> {
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        if !self.venue(actor, place).await?.open {
            return Ok(Page::from_rows(vec![], size, 0, view_cursor, |v| v));
        }
        let (rows, (total, _)) = tokio::try_join!(
            repos::comments::in_place(&self.db, place, actor.user_id, after, size + 1),
            repos::comments::count(&self.db, place),
        )?;
        Ok(Page::from_rows(rows, size, total, view_cursor, |v| v))
    }

    /// One comment, while it is in sight (or the viewer wrote it).
    pub async fn comment(&self, actor: &Actor, id: Uuid) -> AppResult<Option<CommentView>> {
        let Some(c) = repos::comments::find(&self.db, id).await? else {
            return Ok(None);
        };
        let mine = c.user_id.is_some() && c.user_id == actor.user_id;
        if c.deleted_at.is_some() || (c.hidden_at.is_some() && !mine) {
            return Ok(None);
        }
        match self.venue_of(actor, &c).await {
            Ok(v) if v.open => {}
            Ok(_) | Err(AppError::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        }
        Ok(Some(
            repos::comments::view(&self.db, id, actor.user_id).await?,
        ))
    }

    /// Answers to a comment, oldest first.
    pub async fn comment_replies(
        &self,
        actor: &Actor,
        parent: Uuid,
        page: PageRequest,
    ) -> AppResult<Page<CommentView>> {
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let comment = repos::comments::find(&self.db, parent)
            .await?
            .ok_or(AppError::NotFound("comment"))?;
        if !self.venue_of(actor, &comment).await?.open {
            return Ok(Page::from_rows(vec![], size, 0, view_cursor, |v| v));
        }
        let (rows, parent) = tokio::try_join!(
            repos::comments::replies(&self.db, parent, actor.user_id, after, size + 1),
            repos::comments::view(&self.db, parent, actor.user_id),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            parent.reply_count,
            view_cursor,
            |v| v,
        ))
    }

    pub(crate) async fn banned_in(&self, body: &str) -> AppResult<Vec<String>> {
        Ok(find_banned(
            body,
            &repos::comments::banned_words(&self.db).await?,
        ))
    }

    /// Published at once; banned words only put it in the moderators' queue.
    pub async fn add_comment(&self, actor: &Actor, input: CommentInput) -> AppResult<CommentView> {
        let user = actor.require_user()?;
        let body = valid_body(&input.body)?;
        let venue = self.venue(actor, input.place).await?;
        self.require_commenter(actor, &venue).await?;
        self.rate_limiter
            .hit(&format!("comment:{user}"), policy::COMMENTS_PER_USER)?;
        let words = self.banned_in(&body).await?;
        let mut tx = self.db.begin().await?;
        if let Some(parent) = input.parent_id {
            // locked: nobody removes it while the answer goes in
            let parent = repos::comments::lock(&mut *tx, parent)
                .await?
                .filter(|p| p.is_visible() && p.place() == Some(input.place))
                .ok_or(AppError::NotFound("comment"))?;
            if let Some(author) = parent.user_id {
                if repos::profiles::is_blocked(&mut *tx, author, user).await? {
                    return Err(AppError::Forbidden);
                }
            }
            if parent.parent_id.is_some() {
                return Err(AppError::validation("parentId", "answer the first comment"));
            }
        }
        let c = repos::comments::insert(
            &mut *tx,
            &NewComment {
                id: domain::new_id(),
                place: input.place,
                work_id: venue.work,
                parent_id: input.parent_id,
                user_id: user,
                body: &body,
                spoiler: input.spoiler,
                words: &words,
            },
        )
        .await?;
        if c.parent_id.is_some() {
            repos::notifications::notify_about_reply(&mut *tx, c.id).await?;
        }
        let view = repos::comments::view(&mut *tx, c.id, Some(user)).await?;
        tx.commit().await?;
        Ok(view)
    }

    /// Only the author, and only while it is visible.
    pub async fn edit_comment(
        &self,
        actor: &Actor,
        id: Uuid,
        body: &str,
        spoiler: bool,
    ) -> AppResult<CommentView> {
        let user = actor.require_user()?;
        let body = valid_body(body)?;
        let comment = repos::comments::find(&self.db, id)
            .await?
            .filter(|c| c.user_id == Some(user))
            .ok_or(AppError::NotFound("comment"))?;
        let venue = self.venue_of(actor, &comment).await?;
        self.require_commenter(actor, &venue).await?;
        self.rate_limiter
            .hit(&format!("comment:{user}"), policy::COMMENTS_PER_USER)?;
        let words = self.banned_in(&body).await?;
        let mut tx = self.db.begin().await?;
        repos::comments::lock(&mut *tx, id)
            .await?
            .filter(Comment::is_visible)
            .ok_or(AppError::NotFound("comment"))?;
        repos::comments::edit(&mut *tx, id, &body, spoiler, &words).await?;
        let view = repos::comments::view(&mut *tx, id, Some(user)).await?;
        tx.commit().await?;
        Ok(view)
    }

    /// The author erases their own text, always possible.
    pub async fn delete_comment(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        let user = actor.require_user()?;
        let mut tx = self.db.begin().await?;
        repos::comments::lock(&mut *tx, id)
            .await?
            .filter(|c| c.user_id == Some(user))
            .ok_or(AppError::NotFound("comment"))?;
        repos::comments::delete(&mut *tx, id).await?;
        repos::comments::close_reports(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Asks the moderators to look at a comment. Repeating it changes nothing.
    pub async fn report_comment(
        &self,
        actor: &Actor,
        id: Uuid,
        reason: CommentReason,
    ) -> AppResult<()> {
        let user = actor.require_user()?;
        let comment = repos::comments::find(&self.db, id)
            .await?
            .filter(Comment::is_visible)
            .ok_or(AppError::NotFound("comment"))?;
        self.venue_of(actor, &comment).await?;
        if comment.user_id == Some(user) {
            return Err(AppError::validation("id", "this comment is yours"));
        }
        self.rate_limiter
            .hit(&format!("report:{user}"), policy::REPORTS_PER_USER)?;
        let mut tx = self.db.begin().await?;
        repos::comments::lock(&mut *tx, id)
            .await?
            .filter(Comment::is_visible)
            .ok_or(AppError::NotFound("comment"))?;
        if repos::comments::add_report(&mut *tx, id, user, reason).await? {
            repos::comments::enqueue(&mut *tx, id).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    // ----- moderation -----------------------------------------------------

    /// What waits for a decision (oldest first) or what is hidden (latest
    /// first), with the open reports by reason.
    #[allow(clippy::type_complexity)]
    pub async fn comment_queue(
        &self,
        actor: &Actor,
        hidden: bool,
        page: PageRequest,
    ) -> AppResult<Page<(QueuedComment, Vec<(CommentReason, i64)>)>> {
        actor.require(Permission::CommentsModerate)?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::comments::queue(&self.db, hidden, after, size + 1),
            repos::comments::queue_total(&self.db, hidden),
        )?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.comment.id).collect();
        let mut reports: HashMap<_, _> = repos::comments::open_reports(&self.db, &ids).await?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |r| {
                let c = &r.comment;
                let at = if hidden { c.hidden_at } else { c.queued_at };
                encode_cursor(&TimeCursor(at.unwrap_or(c.created_at), c.id))
            },
            |r| {
                let list = reports.remove(&r.comment.id).unwrap_or_default();
                (r, list)
            },
        ))
    }

    pub async fn pending_comment_count(&self, actor: &Actor) -> AppResult<i64> {
        actor.require(Permission::CommentsModerate)?;
        Ok(repos::comments::queue_total(&self.db, false).await?)
    }

    /// Decides about the text of `version`: if the author changed it in the
    /// meantime, the moderator has to read it again.
    pub async fn moderate_comment(
        &self,
        actor: &Actor,
        id: Uuid,
        version: i32,
        action: Moderation,
    ) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let mut tx = self.db.begin().await?;
        let c = repos::comments::lock(&mut *tx, id)
            .await?
            .filter(|c| c.deleted_at.is_none())
            .ok_or(AppError::NotFound("comment"))?;
        if c.version != version {
            return Err(AppError::Conflict("the comment was edited".into()));
        }
        let hidden = c.hidden_at.is_some();
        let (name, hide, spoiler) = match action {
            // someone hid it first: only an explicit restore shows it again
            Moderation::Keep | Moderation::MarkSpoiler if hidden => {
                return Err(AppError::Conflict("the comment is hidden".into()))
            }
            Moderation::Keep => ("comment.kept", false, c.spoiler),
            Moderation::MarkSpoiler => ("comment.spoiler_marked", false, true),
            Moderation::Hide => ("comment.hidden", true, c.spoiler),
            Moderation::Restore => ("comment.restored", false, c.spoiler),
            Moderation::Delete => ("comment.deleted", hidden, c.spoiler),
        };
        if action == Moderation::Delete {
            repos::comments::delete(&mut *tx, id).await?;
        } else {
            repos::comments::settle(&mut *tx, id, hide, spoiler).await?;
        }
        repos::comments::close_reports(&mut *tx, id).await?;
        // the text stays out of the trail: its author can erase it
        audit::record(
            &mut *tx,
            actor,
            name,
            "comment",
            Some(id),
            json!({ "author": c.user_id, "chapter": c.chapter_id, "list": c.list_id, "words": c.words }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn comment_settings(&self, actor: &Actor) -> AppResult<CommentSettings> {
        actor.require(Permission::CommentsModerate)?;
        let (enabled, words, suspensions, disabled_works) = tokio::try_join!(
            repos::comments::site_enabled(&self.db),
            repos::comments::banned_words(&self.db),
            repos::comments::suspensions(&self.db, SUSPENSIONS_LISTED),
            repos::comments::disabled_works(&self.db, SUSPENSIONS_LISTED),
        )?;
        Ok(CommentSettings {
            enabled,
            banned_words: words.into_iter().map(|w| w.1).collect(),
            suspensions,
            disabled_works,
        })
    }

    /// Whether comments are on in a work, whatever the site setting.
    pub async fn work_comments_enabled(&self, actor: &Actor, work: Uuid) -> AppResult<bool> {
        actor.require(Permission::CommentsModerate)?;
        repos::comments::work_enabled(&self.db, work)
            .await?
            .ok_or(AppError::NotFound("work"))
    }

    /// Turns comments on or off in one work, or in the whole site.
    pub async fn set_comments_enabled(
        &self,
        actor: &Actor,
        work: Option<Uuid>,
        on: bool,
    ) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let mut tx = self.db.begin().await?;
        let (changed, entity) = match work {
            None => (
                repos::comments::set_site_enabled(&mut *tx, on).await?,
                "comment_settings",
            ),
            Some(w) => {
                repos::comments::work_enabled(&mut *tx, w)
                    .await?
                    .ok_or(AppError::NotFound("work"))?;
                (
                    repos::comments::set_work_enabled(&mut *tx, w, on).await?,
                    "work",
                )
            }
        };
        if changed {
            let action = if on {
                "comments.enabled"
            } else {
                "comments.disabled"
            };
            audit::record(&mut *tx, actor, action, entity, work, json!({})).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Watches a word or expression from now on; published comments are not
    /// searched. Case, accents and punctuation make no difference.
    pub async fn add_banned_word(&self, actor: &Actor, word: &str) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let word = word.split_whitespace().collect::<Vec<_>>().join(" ");
        validate_len("word", &word, 2, MAX_BANNED_WORD)?;
        let folded = fold_words(&word);
        if folded.chars().count() < 2 {
            return Err(AppError::validation("word", "use letters or numbers"));
        }
        let mut tx = self.db.begin().await?;
        if repos::comments::banned_words(&mut *tx).await?.len() >= MAX_BANNED_WORDS {
            return Err(AppError::Conflict("the list is full".into()));
        }
        if repos::comments::add_banned_word(&mut *tx, &folded, &word, actor.user_id).await? {
            audit::record(
                &mut *tx,
                actor,
                "banned_word.added",
                "banned_word",
                None,
                json!({ "word": word }),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn remove_banned_word(&self, actor: &Actor, word: &str) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let mut tx = self.db.begin().await?;
        if repos::comments::remove_banned_word(&mut *tx, &fold_words(word)).await? {
            audit::record(
                &mut *tx,
                actor,
                "banned_word.removed",
                "banned_word",
                None,
                json!({ "word": word.trim() }),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Stops a person from commenting, for some days or until lifted. They
    /// keep reading and can still delete what they wrote.
    pub async fn suspend_commenter(
        &self,
        actor: &Actor,
        user: Uuid,
        days: Option<i32>,
        reason: &str,
    ) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let reason = reason.trim();
        validate_len("reason", reason, 0, 500)?;
        if days.is_some_and(|d| !(1..=MAX_SUSPENSION_DAYS).contains(&d)) {
            return Err(AppError::validation(
                "days",
                &format!("must be between 1 and {MAX_SUSPENSION_DAYS}"),
            ));
        }
        let profile = self
            .load_profile(user)
            .await?
            .ok_or(AppError::NotFound("user"))?;
        // moderators do not silence each other (nor themselves)
        if profile.permissions.contains(&Permission::CommentsModerate) {
            return Err(AppError::Forbidden);
        }
        let until = days.map(|d| Utc::now() + Duration::days(d.into()));
        let mut tx = self.db.begin().await?;
        repos::comments::suspend(&mut *tx, user, until, reason, actor.user_id).await?;
        audit::record(
            &mut *tx,
            actor,
            "user.comments_suspended",
            "user",
            Some(user),
            json!({ "until": until, "reason": reason }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn unsuspend_commenter(&self, actor: &Actor, user: Uuid) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let mut tx = self.db.begin().await?;
        if repos::comments::unsuspend(&mut *tx, user).await? {
            audit::record(
                &mut *tx,
                actor,
                "user.comments_unsuspended",
                "user",
                Some(user),
                json!({}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
