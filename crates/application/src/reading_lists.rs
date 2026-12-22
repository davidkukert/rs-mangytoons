//! Lists of works made by readers.

use std::collections::HashMap;

use domain::{
    catalog::Work,
    comment::{clean_comment, CommentReason},
    notification::NotificationKind,
    reading_list::*,
    validation::validate_len,
    Permission,
};
use infrastructure::repos;
pub use infrastructure::repos::reading_lists::QueuedList;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

#[derive(Serialize, Deserialize)]
struct PositionCursor(i32, Uuid);

const LIST: AppError = AppError::NotFound("list");

fn texts(title: &str, description: &str) -> AppResult<(String, String)> {
    let title = clean_comment(title)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let description = clean_comment(description);
    validate_len("title", &title, 1, MAX_LIST_TITLE)?;
    validate_len("description", &description, 0, MAX_LIST_DESCRIPTION)?;
    Ok((title, description))
}

impl App {
    /// The most recently changed first.
    pub async fn my_lists(&self, actor: &Actor) -> AppResult<Vec<ReadingList>> {
        let user = actor.require_user()?;
        Ok(repos::reading_lists::of_user(&self.db, user).await?)
    }

    /// Ids of the actor's lists that have the work.
    pub async fn my_lists_with(&self, actor: &Actor, work: Uuid) -> AppResult<Vec<Uuid>> {
        let user = actor.require_user()?;
        Ok(repos::reading_lists::with_work(&self.db, user, work).await?)
    }

    /// Its owner always sees a list; the others, while it is listed.
    pub fn may_see_list(&self, actor: &Actor, list: &ReadingList) -> bool {
        list.listed || actor.user_id == Some(list.user_id)
    }

    /// `None` when it does not exist or is not public.
    pub async fn reading_list(&self, actor: &Actor, id: Uuid) -> AppResult<Option<ReadingList>> {
        Ok(repos::reading_lists::find(&self.db, id)
            .await?
            .filter(|l| self.may_see_list(actor, l)))
    }

    /// Only call it with lists the actor can see.
    pub async fn works_of_list(&self, id: Uuid, page: PageRequest) -> AppResult<Page<Work>> {
        let size = page.size()?;
        let after = page.cursor::<PositionCursor>()?.map(|c| (c.0, c.1));
        let (rows, previews) = tokio::try_join!(
            repos::reading_lists::works(&self.db, id, after, size + 1),
            repos::reading_lists::previews(&self.db, std::slice::from_ref(&id), 1),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            previews.get(&id).map_or(0, |p| p.0),
            |(position, w)| encode_cursor(&PositionCursor(*position, w.id)),
            |(_, w)| w,
        ))
    }

    /// `(readable works, the first ones)` of each list.
    pub async fn list_previews(
        &self,
        ids: &[Uuid],
        limit: i64,
    ) -> AppResult<HashMap<Uuid, (i64, Vec<Work>)>> {
        Ok(repos::reading_lists::previews(&self.db, ids, limit).await?)
    }

    pub async fn save_list(
        &self,
        actor: &Actor,
        id: Option<Uuid>,
        title: &str,
        description: &str,
    ) -> AppResult<ReadingList> {
        let user = actor.require_user()?;
        let (title, description) = texts(title, description)?;
        let words = self.banned_in(&format!("{title}\n{description}")).await?;
        let mut tx = self.db.begin().await?;
        let saved = match id {
            Some(id) => {
                let list = repos::reading_lists::lock(&mut *tx, id)
                    .await?
                    .filter(|l| l.user_id == user)
                    .ok_or(LIST)?;
                if list.title == title && list.description == description {
                    return Ok(list);
                }
                if list.is_public {
                    self.require_publisher(user).await?;
                }
                repos::reading_lists::update(&mut *tx, id, &title, &description, &words).await?;
                let list = repos::reading_lists::requeue(&mut *tx, id).await?;
                repos::reading_lists::announce(&mut *tx, id).await?;
                list
            }
            None => {
                if repos::reading_lists::lock_and_count(&mut tx, user).await? >= MAX_LISTS {
                    return Err(AppError::Conflict(format!("at most {MAX_LISTS} lists")));
                }
                repos::reading_lists::insert(&mut *tx, user, &title, &description).await?
            }
        };
        tx.commit().await?;
        Ok(saved)
    }

    pub async fn delete_list(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        let user = actor.require_user()?;
        let mut tx = self.db.begin().await?;
        repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| l.user_id == user)
            .ok_or(LIST)?;
        repos::reading_lists::delete(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Adds the work at the end or takes it out. Repeating changes nothing.
    pub async fn set_work_in_list(
        &self,
        actor: &Actor,
        id: Uuid,
        work: Uuid,
        present: bool,
    ) -> AppResult<ReadingList> {
        let user = actor.require_user()?;
        if present {
            repos::works::find_by_id(&self.db, work)
                .await?
                .filter(|w| w.is_publicly_visible())
                .ok_or(AppError::NotFound("work"))?;
        }
        let mut tx = self.db.begin().await?;
        let list = repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| l.user_id == user)
            .ok_or(LIST)?;
        let changed = if present {
            repos::reading_lists::add(&mut *tx, id, work).await?
        } else {
            repos::reading_lists::remove(&mut *tx, id, work).await?
        };
        if !changed {
            return Ok(list);
        }
        if present && repos::reading_lists::size(&mut *tx, id).await? > MAX_LIST_WORKS {
            return Err(AppError::Conflict(format!(
                "at most {MAX_LIST_WORKS} works"
            )));
        }
        let list = repos::reading_lists::touch(&mut *tx, id).await?;
        if present {
            repos::reading_lists::announce(&mut *tx, id).await?;
        }
        tx.commit().await?;
        Ok(list)
    }

    /// The given works first, in this order. Works that left the list in the
    /// meantime are ignored and the ones that entered stay at the end.
    pub async fn reorder_list(
        &self,
        actor: &Actor,
        id: Uuid,
        works: &[Uuid],
    ) -> AppResult<ReadingList> {
        let user = actor.require_user()?;
        if works.len() > MAX_LIST_WORKS as usize {
            return Err(AppError::validation("workIds", "too many works"));
        }
        let works = crate::catalog_admin::dedup(works);
        let mut tx = self.db.begin().await?;
        repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| l.user_id == user)
            .ok_or(LIST)?;
        repos::reading_lists::reorder(&mut *tx, id, &works).await?;
        let list = repos::reading_lists::touch(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(list)
    }

    // ----- public lists ---------------------------------------------------

    pub async fn lists_by_ids(&self, ids: &[Uuid]) -> AppResult<Vec<ReadingList>> {
        Ok(repos::reading_lists::by_ids(&self.db, ids).await?)
    }

    pub async fn public_lists_enabled(&self) -> AppResult<bool> {
        Ok(repos::reading_lists::enabled(&self.db).await?)
    }

    /// Who may put texts in front of everyone now.
    pub(crate) async fn require_publisher(&self, user: Uuid) -> AppResult<()> {
        if repos::comments::suspension(&self.db, user).await?.is_some() {
            return Err(AppError::Forbidden);
        }
        self.rate_limiter
            .hit(&format!("list:{user}"), policy::COMMENTS_PER_USER)
    }

    /// Publishes a list or takes it back. With banned words in its texts it
    /// waits for a moderator first.
    pub async fn set_list_public(
        &self,
        actor: &Actor,
        id: Uuid,
        public: bool,
    ) -> AppResult<ReadingList> {
        let user = actor.require_user()?;
        let list = repos::reading_lists::find(&self.db, id)
            .await?
            .filter(|l| l.user_id == user)
            .ok_or(LIST)?;
        if list.is_public == public {
            return Ok(list);
        }
        if public {
            if !self.public_lists_enabled().await? {
                return Err(AppError::Conflict("public lists are off".into()));
            }
            self.require_publisher(user).await?;
        }
        let banned = repos::comments::banned_words(&self.db).await?;
        let mut tx = self.db.begin().await?;
        // read again: the texts may have changed in the meantime
        let list = repos::reading_lists::lock(&mut *tx, id)
            .await?
            .ok_or(LIST)?;
        let words =
            domain::comment::find_banned(&format!("{}\n{}", list.title, list.description), &banned);
        repos::reading_lists::set_public(&mut *tx, id, public, &words).await?;
        let list = repos::reading_lists::requeue(&mut *tx, id).await?;
        repos::reading_lists::announce(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(list)
    }

    pub async fn list_reported(&self, actor: &Actor, list: &ReadingList) -> AppResult<bool> {
        match actor.user_id {
            Some(u) => Ok(repos::reading_lists::reported(&self.db, list, u).await?),
            None => Ok(false),
        }
    }

    /// Asks the moderators to look at a public list, which stays up.
    pub async fn report_list(
        &self,
        actor: &Actor,
        id: Uuid,
        reason: CommentReason,
    ) -> AppResult<()> {
        let user = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("report:{user}"), policy::REPORTS_PER_USER)?;
        let mut tx = self.db.begin().await?;
        let list = repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| self.may_see_list(actor, l))
            .ok_or(LIST)?;
        if list.user_id == user {
            return Err(AppError::validation("id", "this list is yours"));
        }
        repos::reading_lists::add_report(&mut *tx, &list, user, reason).await?;
        repos::reading_lists::requeue(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Lists waiting for a decision (oldest first) or hidden (latest first),
    /// with the open reports by reason.
    #[allow(clippy::type_complexity)]
    pub async fn list_queue(
        &self,
        actor: &Actor,
        hidden: bool,
        page: PageRequest,
    ) -> AppResult<Page<(QueuedList, Vec<(CommentReason, i64)>)>> {
        actor.require(Permission::CommentsModerate)?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::reading_lists::queue(&self.db, hidden, after, size + 1),
            repos::reading_lists::queue_total(&self.db, hidden),
        )?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.list.id).collect();
        let mut reports = repos::reading_lists::open_reports(&self.db, &ids).await?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |r| {
                let l = &r.list;
                let at = if hidden { l.hidden_at } else { l.queued_at };
                encode_cursor(&TimeCursor(at.unwrap_or(l.created_at), l.id))
            },
            |r| {
                let list = reports.remove(&r.list.id).unwrap_or_default();
                (r, list)
            },
        ))
    }

    pub async fn pending_list_count(&self, actor: &Actor) -> AppResult<i64> {
        actor.require(Permission::CommentsModerate)?;
        Ok(repos::reading_lists::queue_total(&self.db, false).await?)
    }

    /// Decides about the texts of `version`. The owner is told when what they
    /// see changes.
    pub async fn moderate_list(
        &self,
        actor: &Actor,
        id: Uuid,
        version: i32,
        decision: ListDecision,
    ) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let mut tx = self.db.begin().await?;
        // private lists are nobody else's business
        let list = repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| l.is_public || l.hidden_at.is_some())
            .ok_or(LIST)?;
        if list.version != version {
            return Err(AppError::Conflict("the list was edited".into()));
        }
        let hidden = list.hidden_at.is_some();
        let awaiting = list.awaits_approval();
        let (action, notice) = match decision {
            ListDecision::Restore if hidden => {
                repos::reading_lists::approve(&mut *tx, id).await?;
                ("list.restored", Some(NotificationKind::ListRestored))
            }
            ListDecision::Restore => {
                return Err(AppError::Conflict("the list is not hidden".into()))
            }
            _ if hidden => return Err(AppError::Conflict("the list is hidden".into())),
            ListDecision::Approve => {
                repos::reading_lists::approve(&mut *tx, id).await?;
                (
                    "list.approved",
                    awaiting.then_some(NotificationKind::ListApproved),
                )
            }
            ListDecision::Refuse if awaiting => {
                repos::reading_lists::refuse(&mut *tx, id).await?;
                ("list.refused", Some(NotificationKind::ListRefused))
            }
            ListDecision::Refuse => {
                return Err(AppError::Conflict("the list is already published".into()))
            }
            ListDecision::Hide => {
                repos::reading_lists::hide(&mut *tx, id).await?;
                ("list.hidden", Some(NotificationKind::ListHidden))
            }
        };
        repos::reading_lists::close_reports(&mut *tx, id).await?;
        repos::reading_lists::requeue(&mut *tx, id).await?;
        repos::reading_lists::announce(&mut *tx, id).await?;
        if let Some(kind) = notice {
            repos::notifications::notify_about_list(&mut *tx, list.user_id, kind, id).await?;
        }
        audit::record(
            &mut *tx,
            actor,
            action,
            "reading_list",
            Some(id),
            json!({ "owner": list.user_id, "words": list.words }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Turns public lists on or off in the whole site. Nothing is erased.
    pub async fn set_public_lists_enabled(&self, actor: &Actor, on: bool) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let mut tx = self.db.begin().await?;
        if repos::reading_lists::set_enabled(&mut *tx, on).await? {
            let action = if on {
                "public_lists.enabled"
            } else {
                "public_lists.disabled"
            };
            audit::record(&mut *tx, actor, action, "comment_settings", None, json!({})).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    // ----- finding and liking ---------------------------------------------

    /// Public lists with something to read, by the latest or the most liked.
    pub async fn public_lists(
        &self,
        name: Option<&str>,
        work: Option<Uuid>,
        most_liked: bool,
        page: PageRequest,
    ) -> AppResult<Page<ReadingList>> {
        let size = page.size()?;
        let q = repos::reading_lists::ListSearch {
            name,
            work,
            owner: None,
        };
        if most_liked {
            let total = repos::reading_lists::count_public(&self.db, &q).await?;
            let after = page.cursor::<PositionCursor>()?.map(|c| (c.0, c.1));
            let rows = repos::reading_lists::most_liked(&self.db, &q, after, size + 1).await?;
            return Ok(Page::from_rows(
                rows,
                size,
                total,
                |l| encode_cursor(&PositionCursor(l.like_count, l.id)),
                |l| l,
            ));
        }
        self.recent_lists(&q, page).await
    }

    /// Public lists, the latest published first.
    pub(crate) async fn recent_lists(
        &self,
        q: &repos::reading_lists::ListSearch<'_>,
        page: PageRequest,
    ) -> AppResult<Page<ReadingList>> {
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::reading_lists::recent(&self.db, q, after, size + 1),
            repos::reading_lists::count_public(&self.db, q),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |l| encode_cursor(&TimeCursor(l.published_at.unwrap_or(l.created_at), l.id)),
            |l| l,
        ))
    }

    /// Repeating changes nothing.
    pub async fn set_list_liked(
        &self,
        actor: &Actor,
        id: Uuid,
        liked: bool,
    ) -> AppResult<ReadingList> {
        let user = actor.require_user()?;
        let mut tx = self.db.begin().await?;
        let list = repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| self.may_see_list(actor, l))
            .ok_or(LIST)?;
        if list.user_id == user {
            return Err(AppError::validation("id", "this list is yours"));
        }
        repos::reading_lists::set_liked(&mut tx, id, user, liked).await?;
        let list = repos::reading_lists::find(&mut *tx, id)
            .await?
            .ok_or(LIST)?;
        tx.commit().await?;
        Ok(list)
    }

    pub async fn list_liked(&self, actor: &Actor, id: Uuid) -> AppResult<bool> {
        match actor.user_id {
            Some(u) => Ok(repos::reading_lists::is_liked(&self.db, id, u).await?),
            None => Ok(false),
        }
    }

    /// Lists the actor liked, while they are public.
    pub async fn my_liked_lists(
        &self,
        actor: &Actor,
        page: PageRequest,
    ) -> AppResult<Page<ReadingList>> {
        let user = actor.require_user()?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::reading_lists::liked_by(&self.db, user, after, size + 1),
            repos::reading_lists::count_liked_by(&self.db, user),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |(at, l)| encode_cursor(&TimeCursor(*at, l.id)),
            |(_, l)| l,
        ))
    }
}
