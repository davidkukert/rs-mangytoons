//! Public pages of readers, following and blocking.

use domain::{
    comment::{clean_comment, find_banned, CommentReason},
    notification::NotificationKind,
    profile::*,
    reading_list::{ListDecision, ReadingList},
    validation::validate_len,
    Permission,
};
pub use infrastructure::repos::profiles::{Block, QueuedProfile, Relation};
use infrastructure::repos::{self, profiles::ProfileChange};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

const PROFILE: AppError = AppError::NotFound("profile");

#[derive(Debug, Clone)]
pub struct ProfileInput {
    pub is_public: bool,
    pub bio: String,
    pub show_lists: bool,
    pub show_since: bool,
}

/// Someone met around the site, whose account id is never shown.
#[derive(Debug, Clone, Copy)]
pub enum PersonRef {
    Profile(Uuid),
    Comment(Uuid),
    List(Uuid),
}

fn text_of(name: &str, bio: &str) -> String {
    format!("{name}\n{bio}")
}

impl App {
    /// `None` when it does not exist, is not public or its owner blocked the
    /// viewer. The owner always sees it.
    pub async fn profile(&self, actor: &Actor, id: Uuid) -> AppResult<Option<(Profile, Relation)>> {
        let Some(profile) = repos::profiles::find(&self.db, id).await? else {
            return Ok(None);
        };
        let relation = self.relation_with(actor, &profile).await?;
        let mine = actor.user_id == Some(profile.user_id);
        Ok((mine || (profile.listed && !relation.blocked_by)).then_some((profile, relation)))
    }

    async fn relation_with(&self, actor: &Actor, profile: &Profile) -> AppResult<Relation> {
        match actor.user_id {
            Some(u) if u != profile.user_id => {
                Ok(repos::profiles::relation(&self.db, u, profile).await?)
            }
            _ => Ok(Relation::default()),
        }
    }

    /// Open pages by account: `(account, page)`.
    pub async fn open_profiles(&self, users: &[Uuid]) -> AppResult<Vec<(Uuid, Uuid)>> {
        Ok(repos::profiles::open_of_users(&self.db, users).await?)
    }

    /// `None` while the actor never touched it.
    pub async fn my_profile(&self, actor: &Actor) -> AppResult<Option<Profile>> {
        let user = actor.require_user()?;
        Ok(repos::profiles::of_user(&self.db, user).await?)
    }

    /// Public lists of the owner, the latest published first; none when they
    /// chose not to show them.
    pub async fn lists_of_profile(
        &self,
        profile: &Profile,
        page: PageRequest,
    ) -> AppResult<Page<ReadingList>> {
        if !profile.show_lists {
            return Ok(Page::from_rows(vec![], 0, 0, |_| String::new(), |l| l));
        }
        self.recent_lists(
            &repos::reading_lists::ListSearch {
                owner: Some(profile.user_id),
                ..Default::default()
            },
            page,
        )
        .await
    }

    /// Texts with banned words take the page out of sight until a moderator
    /// approves them.
    pub async fn save_profile(&self, actor: &Actor, input: ProfileInput) -> AppResult<Profile> {
        let user = actor.require_user()?;
        let bio = clean_comment(&input.bio);
        validate_len("bio", &bio, 0, MAX_BIO)?;
        let banned = repos::comments::banned_words(&self.db).await?;
        let mut tx = self.db.begin().await?;
        let before = repos::profiles::ensure(&mut tx, user).await?;
        let new_texts = before.bio != bio;
        if input.is_public && (new_texts || !before.is_public) {
            self.require_publisher(user).await?;
        }
        let words = if new_texts || before.is_public != input.is_public {
            find_banned(&text_of(&before.name, &bio), &banned)
        } else {
            before.words
        };
        repos::profiles::update(
            &mut *tx,
            before.id,
            &ProfileChange {
                is_public: input.is_public,
                bio: &bio,
                show_lists: input.show_lists,
                show_since: input.show_since,
                words: &words,
                new_texts,
            },
        )
        .await?;
        repos::profiles::requeue(&mut *tx, before.id).await?;
        let saved = repos::profiles::find(&mut *tx, before.id)
            .await?
            .ok_or(PROFILE)?;
        tx.commit().await?;
        Ok(saved)
    }

    /// The name of the account is on the page too: a new one goes through the
    /// same check. Runs in the transaction that changes it.
    pub(crate) async fn recheck_profile(
        &self,
        tx: &mut infrastructure::db::PgConnection,
        user: Uuid,
        banned: &[(String, String)],
    ) -> AppResult<()> {
        let Some(p) = repos::profiles::lock_of_user(&mut *tx, user).await? else {
            return Ok(());
        };
        repos::profiles::update(
            &mut *tx,
            p.id,
            &ProfileChange {
                is_public: p.is_public,
                bio: &p.bio,
                show_lists: p.show_lists,
                show_since: p.show_since,
                words: &find_banned(&text_of(&p.name, &p.bio), banned),
                new_texts: true,
            },
        )
        .await?;
        repos::profiles::requeue(&mut *tx, p.id).await?;
        Ok(())
    }

    // ----- following and blocking -----------------------------------------

    /// Repeating changes nothing.
    pub async fn set_following(
        &self,
        actor: &Actor,
        id: Uuid,
        following: bool,
    ) -> AppResult<(Profile, Relation)> {
        let user = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("follow:{user}"), policy::FOLLOWS_PER_USER)?;
        let owner = repos::profiles::find(&self.db, id)
            .await?
            .ok_or(PROFILE)?
            .user_id;
        if owner == user {
            return Err(AppError::validation("id", "this page is yours"));
        }
        let mut tx = self.db.begin().await?;
        repos::profiles::lock_pair(&mut tx, user, owner).await?;
        if following {
            let profile = repos::profiles::find(&mut *tx, id).await?.ok_or(PROFILE)?;
            let r = repos::profiles::relation(&mut *tx, user, &profile).await?;
            if !profile.listed || r.blocked_by {
                return Err(PROFILE);
            }
            if r.blocked {
                return Err(AppError::Conflict("you blocked this person".into()));
            }
            repos::profiles::follow(&mut *tx, user, owner).await?;
        } else {
            repos::profiles::unfollow(&mut *tx, user, owner).await?;
        }
        tx.commit().await?;
        self.profile(actor, id).await?.ok_or(PROFILE)
    }

    /// People the actor follows, while their pages are open.
    pub async fn my_following(&self, actor: &Actor, page: PageRequest) -> AppResult<Page<Profile>> {
        let user = actor.require_user()?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::profiles::followed_by(&self.db, user, after, size + 1),
            repos::profiles::count_followed_by(&self.db, user),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |(at, p)| encode_cursor(&TimeCursor(*at, p.id)),
            |(_, p)| p,
        ))
    }

    pub async fn my_blocks(&self, actor: &Actor) -> AppResult<Vec<Block>> {
        let user = actor.require_user()?;
        Ok(repos::profiles::blocks(&self.db, user).await?)
    }

    /// The account behind something the actor can see.
    async fn account_of(&self, actor: &Actor, person: PersonRef) -> AppResult<Uuid> {
        let id = match person {
            PersonRef::Profile(id) => self.profile(actor, id).await?.map(|p| p.0.user_id),
            PersonRef::List(id) => self.reading_list(actor, id).await?.map(|l| l.user_id),
            PersonRef::Comment(id) => self
                .comment(actor, id)
                .await?
                .and_then(|c| c.comment.user_id),
        };
        id.ok_or(AppError::NotFound("person"))
    }

    /// The other no longer opens the actor's page, follows them or answers
    /// their comments, and is not told. Repeating changes nothing.
    pub async fn set_blocked(
        &self,
        actor: &Actor,
        person: PersonRef,
        blocked: bool,
    ) -> AppResult<()> {
        let user = actor.require_user()?;
        let other = self.account_of(actor, person).await?;
        if other == user {
            return Err(AppError::validation("person", "this is you"));
        }
        self.rate_limiter
            .hit(&format!("follow:{user}"), policy::FOLLOWS_PER_USER)?;
        let mut tx = self.db.begin().await?;
        repos::profiles::lock_pair(&mut tx, user, other).await?;
        if blocked {
            if repos::profiles::count_blocks(&mut *tx, user).await? >= MAX_BLOCKS {
                return Err(AppError::Conflict(format!("at most {MAX_BLOCKS} blocks")));
            }
            repos::profiles::block(&mut tx, user, other).await?;
        } else {
            repos::profiles::unblock_person(&mut *tx, user, other).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Takes back one of `my_blocks`.
    pub async fn unblock(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        let user = actor.require_user()?;
        Ok(repos::profiles::unblock(&self.db, user, id).await?)
    }

    // ----- moderation -----------------------------------------------------

    /// Asks the moderators to look at a page, which stays up.
    pub async fn report_profile(
        &self,
        actor: &Actor,
        id: Uuid,
        reason: CommentReason,
    ) -> AppResult<()> {
        let user = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("report:{user}"), policy::REPORTS_PER_USER)?;
        let mut tx = self.db.begin().await?;
        let profile = repos::profiles::lock(&mut *tx, id).await?.ok_or(PROFILE)?;
        if profile.user_id == user {
            return Err(AppError::validation("id", "this page is yours"));
        }
        if !profile.listed || repos::profiles::is_blocked(&mut *tx, profile.user_id, user).await? {
            return Err(PROFILE);
        }
        repos::profiles::add_report(&mut *tx, &profile, user, reason).await?;
        repos::profiles::requeue(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Pages waiting for a decision (oldest first) or hidden (latest first),
    /// with the open reports by reason.
    #[allow(clippy::type_complexity)]
    pub async fn profile_queue(
        &self,
        actor: &Actor,
        hidden: bool,
        page: PageRequest,
    ) -> AppResult<Page<(QueuedProfile, Vec<(CommentReason, i64)>)>> {
        actor.require(Permission::CommentsModerate)?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::profiles::queue(&self.db, hidden, after, size + 1),
            repos::profiles::queue_total(&self.db, hidden),
        )?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.profile.id).collect();
        let mut reports = repos::profiles::open_reports(&self.db, &ids).await?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |r| {
                let p = &r.profile;
                let at = if hidden { p.hidden_at } else { p.queued_at };
                encode_cursor(&TimeCursor(at.unwrap_or(p.updated_at), p.id))
            },
            |r| {
                let list = reports.remove(&r.profile.id).unwrap_or_default();
                (r, list)
            },
        ))
    }

    pub async fn pending_profile_count(&self, actor: &Actor) -> AppResult<i64> {
        actor.require(Permission::CommentsModerate)?;
        Ok(repos::profiles::queue_total(&self.db, false).await?)
    }

    /// Decides about the texts of `version`. The owner is told when what they
    /// see changes.
    pub async fn moderate_profile(
        &self,
        actor: &Actor,
        id: Uuid,
        version: i32,
        decision: ListDecision,
    ) -> AppResult<()> {
        actor.require(Permission::CommentsModerate)?;
        let mut tx = self.db.begin().await?;
        let p = repos::profiles::lock(&mut *tx, id)
            .await?
            .filter(|p| p.is_public || p.hidden_at.is_some())
            .ok_or(PROFILE)?;
        if p.version != version {
            return Err(AppError::Conflict("the profile was edited".into()));
        }
        let hidden = p.hidden_at.is_some();
        let awaiting = p.awaits_approval();
        let (action, notice) = match decision {
            ListDecision::Restore if hidden => {
                repos::profiles::approve(&mut *tx, id).await?;
                ("profile.restored", Some(NotificationKind::ProfileRestored))
            }
            ListDecision::Restore => {
                return Err(AppError::Conflict("the profile is not hidden".into()))
            }
            _ if hidden => return Err(AppError::Conflict("the profile is hidden".into())),
            ListDecision::Approve => {
                repos::profiles::approve(&mut *tx, id).await?;
                (
                    "profile.approved",
                    awaiting.then_some(NotificationKind::ProfileApproved),
                )
            }
            ListDecision::Refuse if awaiting => {
                repos::profiles::refuse(&mut *tx, id).await?;
                ("profile.refused", Some(NotificationKind::ProfileRefused))
            }
            ListDecision::Refuse => {
                return Err(AppError::Conflict("the profile is already public".into()))
            }
            ListDecision::Hide => {
                repos::profiles::hide(&mut *tx, id).await?;
                ("profile.hidden", Some(NotificationKind::ProfileHidden))
            }
        };
        repos::profiles::close_reports(&mut *tx, id).await?;
        repos::profiles::requeue(&mut *tx, id).await?;
        if let Some(kind) = notice {
            repos::notifications::notify_about_profile(&mut *tx, p.user_id, kind).await?;
        }
        audit::record(
            &mut *tx,
            actor,
            action,
            "profile",
            Some(id),
            json!({ "owner": p.user_id, "words": p.words }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
