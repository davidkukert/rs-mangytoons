//! Groups that translate: who they are and what they are credited for.

use std::collections::HashMap;

use chrono::Utc;
use domain::{
    content::{Chapter, ChapterStatus, MediaKind},
    group::{
        is_public_url, ChapterReview, GroupDraft, GroupReason, GroupRequest, GroupRole,
        GroupStatus, ReviewState, ScanGroup, SuggestionStatus, WorkSuggestion, DECLARATION,
        MAX_CREDITS, MAX_MEMBERS,
    },
    notification::NotificationKind,
    validation::validate_len,
    Permission, Timestamp,
};
use infrastructure::repos;
pub use infrastructure::repos::groups::{GroupReport, Member, Membership};
use infrastructure::repos::stats::{ChapterReading, ReadingDay};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    content::{
        lock_for_change, not_deleted, publish_locked, require_pages, schedule_locked, UploadFile,
    },
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

pub const MAX_CREDITED_AT_ONCE: usize = 500;

#[derive(Serialize, Deserialize)]
struct NameCursor(String, Uuid);

fn taken(e: infrastructure::db::SqlxError) -> AppError {
    if infrastructure::db::is_unique_violation(&e) {
        AppError::Conflict("another group has this name or address".into())
    } else {
        e.into()
    }
}

pub struct Waiting {
    pub chapters: i64,
    pub suggestions: i64,
    pub requests: i64,
    /// Groups with reports, or with takedowns that repeat.
    pub reports: i64,
}

/// What was read of the chapters of a group. Never who read.
pub struct GroupStats {
    pub days: Vec<ReadingDay>,
    /// The most read.
    pub chapters: Vec<ChapterReading>,
}

impl App {
    /// By name. Readers see the active and the closed ones; asking for a
    /// status requires `groups.manage`.
    pub async fn list_groups(
        &self,
        actor: &Actor,
        search: &str,
        status: Option<GroupStatus>,
        followed: bool,
        page: PageRequest,
    ) -> AppResult<Page<ScanGroup>> {
        let by = followed.then(|| actor.require_user()).transpose()?;
        if status.is_some() {
            actor.require(Permission::GroupsManage)?;
        }
        let statuses: Vec<&str> = match status {
            Some(s) => vec![s.as_str()],
            None => vec![GroupStatus::Active.as_str(), GroupStatus::Closed.as_str()],
        };
        let search = search.trim();
        let size = page.size()?;
        let after = page.cursor::<NameCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::groups::list(&self.db, search, &statuses, by, after, size + 1),
            repos::groups::count(&self.db, search, &statuses, by),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |g| encode_cursor(&NameCursor(g.name.to_lowercase(), g.id)),
            |g| g,
        ))
    }

    /// Suspended ones only for `groups.manage`.
    pub fn may_see_group(&self, actor: &Actor, group: &ScanGroup) -> bool {
        group.is_public() || actor.has(Permission::GroupsManage)
    }

    pub async fn get_group(&self, actor: &Actor, id: Uuid) -> AppResult<Option<ScanGroup>> {
        let found = repos::groups::find(&self.db, id).await?;
        Ok(found.filter(|g| self.may_see_group(actor, g)))
    }

    pub async fn get_group_by_slug(
        &self,
        actor: &Actor,
        slug: &str,
    ) -> AppResult<Option<ScanGroup>> {
        let found = repos::groups::find_by_slug(&self.db, slug).await?;
        Ok(found.filter(|g| self.may_see_group(actor, g)))
    }

    pub async fn groups_of_chapters(
        &self,
        ids: &[Uuid],
    ) -> AppResult<HashMap<Uuid, Vec<ScanGroup>>> {
        Ok(repos::groups::of_chapters(&self.db, ids).await?)
    }

    pub async fn groups_of_works(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, Vec<ScanGroup>>> {
        Ok(repos::groups::of_works(&self.db, ids).await?)
    }

    /// `(works, chapters)` readers see.
    pub async fn group_totals(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, (i64, i64)>> {
        Ok(repos::groups::totals(&self.db, ids).await?)
    }

    /// What readers see of a group, the latest first.
    pub async fn group_chapters(&self, group: Uuid, page: PageRequest) -> AppResult<Page<Chapter>> {
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, totals) = tokio::try_join!(
            repos::groups::chapters(&self.db, group, after, size + 1),
            repos::groups::totals(&self.db, std::slice::from_ref(&group)),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            totals.get(&group).map_or(0, |t| t.1),
            |c| encode_cursor(&TimeCursor(c.published_at.unwrap_or(c.created_at), c.id)),
            |c| c,
        ))
    }

    // ----- people ----------------------------------------------------------------

    pub async fn my_groups(&self, user: Uuid) -> AppResult<Vec<Membership>> {
        Ok(repos::groups::memberships(&self.db, user).await?)
    }

    /// Who is in the group, for its people and `groups.manage`.
    pub async fn group_team(&self, actor: &Actor, group: Uuid) -> AppResult<Option<Vec<Member>>> {
        if !actor.works_in(group) && !actor.has(Permission::GroupsManage) {
            return Ok(None);
        }
        Ok(Some(repos::groups::members(&self.db, group).await?))
    }

    /// The works it translates, for its people and `groups.manage`.
    pub async fn group_work_ids(&self, actor: &Actor, group: Uuid) -> AppResult<Option<Vec<Uuid>>> {
        if !actor.works_in(group) && !actor.has(Permission::GroupsManage) {
            return Ok(None);
        }
        Ok(Some(repos::groups::work_ids(&self.db, group).await?))
    }

    /// The person answers in their own account. Only `groups.manage` invites
    /// someone to lead.
    pub async fn invite_to_group(
        &self,
        actor: &Actor,
        group: Uuid,
        username: &str,
        role: GroupRole,
    ) -> AppResult<ScanGroup> {
        let me = require_lead(actor, group)?;
        if role == GroupRole::Leader {
            actor.require(Permission::GroupsManage)?;
        }
        self.rate_limiter
            .hit(&format!("invite:{me}"), policy::GROUP_INVITES_PER_USER)?;
        let mut tx = self.db.begin().await?;
        let found = lock_active(&mut tx, group).await?;
        let user = repos::groups::invitable(&mut *tx, username.trim().trim_start_matches('@'), me)
            .await?
            .ok_or_else(|| AppError::validation("username", "nobody has this username"))?;
        if repos::groups::members(&mut *tx, group).await?.len() >= MAX_MEMBERS {
            return Err(AppError::Conflict("the group is full".into()));
        }
        if !repos::groups::invite(&mut *tx, group, user, role, me).await? {
            return Err(AppError::Conflict(
                "already in the group, or invited".into(),
            ));
        }
        let kind = NotificationKind::GroupInvite;
        repos::groups::notify(&mut *tx, &[user], Some(group), kind, "", "").await?;
        self.audit_member(&mut tx, actor, &found, user, "group.member_invited", role)
            .await?;
        tx.commit().await?;
        Ok(found)
    }

    /// Refusing leaves nothing behind.
    pub async fn answer_group_invite(
        &self,
        actor: &Actor,
        group: Uuid,
        accept: bool,
    ) -> AppResult<()> {
        let me = actor.require_user()?;
        let mut tx = self.db.begin().await?;
        let found = repos::groups::lock(&mut tx, group)
            .await?
            .ok_or(AppError::NotFound("invitation"))?;
        let invited = repos::groups::member(&mut *tx, group, me)
            .await?
            .filter(|m| m.joined_at.is_none())
            .ok_or(AppError::NotFound("invitation"))?;
        let action = if accept {
            if found.status != GroupStatus::Active {
                return Err(AppError::Conflict("the group is not active".into()));
            }
            repos::groups::join(&mut *tx, group, me).await?;
            "group.member_joined"
        } else {
            repos::groups::remove_member(&mut tx, group, me).await?;
            "group.invite_refused"
        };
        self.audit_member(&mut tx, actor, &found, me, action, invited.role)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Anyone leaves; who leads removes members, and `groups.manage` anyone.
    pub async fn remove_from_group(&self, actor: &Actor, group: Uuid, user: Uuid) -> AppResult<()> {
        let me = actor.require_user()?;
        if me != user {
            require_lead(actor, group)?;
        }
        let mut tx = self.db.begin().await?;
        let found = repos::groups::lock(&mut tx, group)
            .await?
            .ok_or(AppError::NotFound("group"))?;
        let member = repos::groups::member(&mut *tx, group, user)
            .await?
            .ok_or(AppError::NotFound("member"))?;
        if me != user && member.role == GroupRole::Leader {
            actor.require(Permission::GroupsManage)?;
        }
        repos::groups::remove_member(&mut tx, group, user).await?;
        self.audit_member(
            &mut tx,
            actor,
            &found,
            user,
            "group.member_removed",
            member.role,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn set_group_role(
        &self,
        actor: &Actor,
        group: Uuid,
        user: Uuid,
        role: GroupRole,
    ) -> AppResult<ScanGroup> {
        actor.require(Permission::GroupsManage)?;
        let mut tx = self.db.begin().await?;
        let found = repos::groups::lock(&mut tx, group)
            .await?
            .ok_or(AppError::NotFound("group"))?;
        repos::groups::member(&mut *tx, group, user)
            .await?
            .ok_or(AppError::NotFound("member"))?;
        repos::groups::set_role(&mut *tx, group, user, role).await?;
        self.audit_member(
            &mut tx,
            actor,
            &found,
            user,
            "group.member_role_changed",
            role,
        )
        .await?;
        tx.commit().await?;
        Ok(found)
    }

    /// Whether the person appears on the page of the group: only they choose.
    pub async fn show_in_group(&self, actor: &Actor, group: Uuid, shown: bool) -> AppResult<()> {
        let me = actor.require_user()?;
        if !repos::groups::set_shown(&self.db, group, me, shown).await? {
            return Err(AppError::NotFound("group"));
        }
        Ok(())
    }

    async fn audit_member(
        &self,
        db: &mut infrastructure::db::PgConnection,
        actor: &Actor,
        group: &ScanGroup,
        user: Uuid,
        action: &str,
        role: GroupRole,
    ) -> AppResult<()> {
        let changes = json!({ "name": group.name, "userId": user, "role": role });
        audit::record(db, actor, action, "group", Some(group.id), changes).await
    }

    /// Which works the group translates. Its chapters stay when one is taken
    /// from it, but its people can't touch them anymore.
    pub async fn assign_group_works(
        &self,
        actor: &Actor,
        group: Uuid,
        works: &[Uuid],
        assigned: bool,
    ) -> AppResult<ScanGroup> {
        let me = actor.require(Permission::GroupsManage)?;
        if works.is_empty() || works.len() > 100 {
            return Err(AppError::validation("workIds", "choose 1 to 100 works"));
        }
        let mut tx = self.db.begin().await?;
        let found = repos::groups::lock(&mut tx, group)
            .await?
            .ok_or(AppError::NotFound("group"))?;
        let (action, changed) = if assigned {
            (
                "group.works_assigned",
                repos::groups::assign_works(&mut *tx, group, works, Some(me)).await?,
            )
        } else {
            (
                "group.works_removed",
                repos::groups::unassign_works(&mut *tx, group, works).await?,
            )
        };
        if changed > 0 {
            let changes = json!({ "name": found.name, "workIds": works });
            audit::record(&mut *tx, actor, action, "group", Some(group), changes).await?;
        }
        tx.commit().await?;
        Ok(found)
    }

    // ----- the team of the site --------------------------------------------------

    async fn group_for_management(&self, actor: &Actor, id: Uuid) -> AppResult<ScanGroup> {
        require_lead(actor, id)?;
        repos::groups::find(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("group"))
    }

    /// Creates a group or, with `id`, changes what is written about it. Who
    /// leads it changes all but its name and address.
    pub async fn save_group(
        &self,
        actor: &Actor,
        id: Option<Uuid>,
        mut draft: GroupDraft,
    ) -> AppResult<ScanGroup> {
        let before = match id {
            Some(id) => Some(self.group_for_management(actor, id).await?),
            None => {
                actor.require(Permission::GroupsManage)?;
                None
            }
        };
        if let Some(b) = before
            .as_ref()
            .filter(|_| !actor.has(Permission::GroupsManage))
        {
            draft.name = b.name.clone();
            draft.slug = b.slug.clone();
        }
        draft.normalize_and_validate()?;
        let id = id.unwrap_or_else(domain::new_id);
        let mut tx = self.db.begin().await?;
        let group = repos::groups::upsert(&mut *tx, id, &draft, actor.user_id)
            .await
            .map_err(taken)?;
        let (action, changes) = match &before {
            None => (
                "group.created",
                json!({ "name": group.name, "slug": group.slug }),
            ),
            Some(b) => (
                "group.updated",
                domain::audit::diff(&json!(GroupDraft::of(b)), &json!(draft)),
            ),
        };
        audit::record(&mut *tx, actor, action, "group", Some(id), changes).await?;
        tx.commit().await?;
        Ok(group)
    }

    /// Suspending hides the group; its chapters stay, without its name.
    pub async fn set_group_status(
        &self,
        actor: &Actor,
        id: Uuid,
        status: GroupStatus,
        note: &str,
    ) -> AppResult<ScanGroup> {
        actor.require(Permission::GroupsManage)?;
        let note = note.trim();
        let min = if status == GroupStatus::Suspended {
            10
        } else {
            0
        };
        validate_len("note", note, min, 1000)?;
        let mut tx = self.db.begin().await?;
        let before = repos::groups::lock(&mut tx, id)
            .await?
            .ok_or(AppError::NotFound("group"))?;
        if before.status == status {
            return Ok(before);
        }
        let group = repos::groups::set_status(&mut *tx, id, status, note).await?;
        let unscheduled = match status {
            GroupStatus::Suspended => repos::groups::cancel_schedules(&mut *tx, id).await?,
            _ => 0,
        };
        audit::record(
            &mut *tx,
            actor,
            "group.status_changed",
            "group",
            Some(id),
            json!({ "name": group.name, "status": { "before": before.status, "after": status }, "note": note, "unscheduled": unscheduled }),
        )
        .await?;
        tx.commit().await?;
        Ok(group)
    }

    /// Without a file, takes the picture away.
    pub async fn set_group_logo(
        &self,
        actor: &Actor,
        id: Uuid,
        file: Option<UploadFile>,
    ) -> AppResult<ScanGroup> {
        let before = self.group_for_management(actor, id).await?;
        let Some(file) = file else {
            let Some(old) = before.logo_media_id else {
                return Ok(before);
            };
            let mut tx = self.db.begin().await?;
            let group = repos::groups::set_logo(&mut *tx, id, None).await?;
            repos::works::soft_delete_media(&mut *tx, &[old]).await?;
            self.audit_logo(&mut tx, actor, &group, "removed").await?;
            tx.commit().await?;
            return Ok(group);
        };
        let mut prepared = self
            .prepare_uploads(vec![file], &format!("groups/{id}/logo"))
            .await?;
        let original = prepared[0].1.clone();
        self.store_all(&mut prepared).await?;
        let (p, _) = &prepared[0];
        let result: AppResult<ScanGroup> = async {
            let mut tx = self.db.begin().await?;
            let now = repos::groups::lock(&mut tx, id)
                .await?
                .ok_or(AppError::NotFound("group"))?;
            repos::content::insert_media(&mut *tx, &self.new_media(actor, MediaKind::Cover, p))
                .await?;
            let group = repos::groups::set_logo(&mut *tx, id, Some(p.media_id)).await?;
            if let Some(old) = now.logo_media_id {
                repos::works::soft_delete_media(&mut *tx, &[old]).await?;
            }
            self.audit_logo(&mut tx, actor, &group, "changed").await?;
            tx.commit().await?;
            Ok(group)
        }
        .await;
        if result.is_err() {
            self.delete_objects(std::slice::from_ref(&p.key)).await;
            return result;
        }
        self.make_copies(p.media_id, MediaKind::Cover, &p.key, original)
            .await;
        result
    }

    async fn audit_logo(
        &self,
        db: &mut infrastructure::db::PgConnection,
        actor: &Actor,
        group: &ScanGroup,
        what: &str,
    ) -> AppResult<()> {
        let changes = json!({ "name": group.name, "logo": what });
        audit::record(
            db,
            actor,
            "group.logo_changed",
            "group",
            Some(group.id),
            changes,
        )
        .await
    }

    // ----- sending chapters -------------------------------------------------------

    /// A group sends a chapter, declaring it has authorization: it waits for a
    /// review or, from a trusted group, goes out now or when it is time.
    pub async fn submit_chapter(
        &self,
        actor: &Actor,
        id: Uuid,
        authorized: bool,
        at: Option<Timestamp>,
    ) -> AppResult<Chapter> {
        let me = actor.require_user()?;
        if !authorized {
            return Err(AppError::validation(
                "authorized",
                "say that the group has authorization",
            ));
        }
        if at.is_some_and(|at| at <= Utc::now()) {
            return Err(AppError::validation("at", "must be in the future"));
        }
        let mut tx = self.db.begin().await?;
        let before = lock_for_change(&mut tx, actor, id).await?;
        not_deleted(&before)?;
        require_pages(&before)?;
        if before.publication_status == ChapterStatus::Published {
            return Err(AppError::Conflict("chapter is already published".into()));
        }
        // the team of the site publishes; only a group sends
        let reach = repos::groups::reach(&mut *tx, &actor.group_ids(), id)
            .await?
            .ok_or(AppError::Forbidden)?;
        let subject = repos::groups::chapter_subject(&mut *tx, id).await?;
        repos::groups::declare(&mut *tx, id, reach.group_id, me, &subject, DECLARATION).await?;
        audit::record(
            &mut *tx,
            actor,
            "chapter.submitted",
            "chapter",
            Some(id),
            json!({ "groupId": reach.group_id, "subject": subject, "publishAt": at, "declared": true }),
        )
        .await?;
        let ch = match (reach.trusted, at) {
            (false, _) => {
                repos::groups::submit(&mut *tx, id, reach.group_id, me, at).await?;
                before
            }
            (true, Some(at)) => {
                repos::groups::forget_review(&mut *tx, id).await?;
                schedule_locked(&mut tx, actor, &before, at).await?
            }
            (true, None) => {
                repos::groups::forget_review(&mut *tx, id).await?;
                publish_locked(&mut tx, actor, &before).await?
            }
        };
        tx.commit().await?;
        Ok(ch)
    }

    /// The group takes back what waits for a review, to change it.
    pub async fn withdraw_chapter(&self, actor: &Actor, id: Uuid) -> AppResult<Chapter> {
        let mut tx = self.db.begin().await?;
        let ch = repos::content::lock_chapter(&mut tx, id).await?;
        let reach = repos::groups::reach(&mut *tx, &actor.group_ids(), id).await?;
        let (Some(ch), Some(reach)) = (ch, reach) else {
            actor.require_user()?;
            return Err(AppError::Forbidden);
        };
        if !reach.waiting {
            return Err(AppError::Conflict("chapter is not under review".into()));
        }
        repos::groups::forget_review(&mut *tx, id).await?;
        audit::record(
            &mut *tx,
            actor,
            "chapter.withdrawn",
            "chapter",
            Some(id),
            json!({ "groupId": reach.group_id }),
        )
        .await?;
        tx.commit().await?;
        Ok(ch)
    }

    /// Approving publishes it, or schedules it for the date the group asked.
    /// Returning needs a reason, which the group reads.
    pub async fn review_chapter(
        &self,
        actor: &Actor,
        id: Uuid,
        approve: bool,
        note: &str,
    ) -> AppResult<Chapter> {
        actor.require(Permission::GroupsManage)?;
        let note = note.trim();
        if !approve {
            validate_len("note", note, 5, 1000)?;
        }
        let mut tx = self.db.begin().await?;
        let ch = repos::content::lock_chapter(&mut tx, id)
            .await?
            .ok_or(AppError::NotFound("chapter"))?;
        not_deleted(&ch)?;
        let waiting = repos::groups::reviews_of(&mut *tx, &[id])
            .await?
            .pop()
            .filter(|r| r.state == ReviewState::Waiting)
            .ok_or_else(|| AppError::Conflict("chapter is not under review".into()))?;
        let ch = if approve {
            require_pages(&ch)?;
            match waiting.publish_at.filter(|at| *at > Utc::now()) {
                Some(at) => schedule_locked(&mut tx, actor, &ch, at).await?,
                None => publish_locked(&mut tx, actor, &ch).await?,
            }
        } else {
            repos::groups::decide(&mut *tx, id, false, note, actor.user_id).await?;
            tell_group(&mut tx, &waiting, NotificationKind::GroupReturned, note).await?;
            audit::record(
                &mut *tx,
                actor,
                "chapter.returned",
                "chapter",
                Some(id),
                json!({ "groupId": waiting.group_id, "note": note }),
            )
            .await?;
            ch
        };
        tx.commit().await?;
        Ok(ch)
    }

    /// Chapters that wait for a review, the oldest first.
    pub async fn chapters_to_review(
        &self,
        actor: &Actor,
        page: PageRequest,
    ) -> AppResult<Page<ChapterReview>> {
        actor.require(Permission::GroupsManage)?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::groups::to_review(&self.db, after, size + 1),
            repos::groups::count_to_review(&self.db),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |r| encode_cursor(&TimeCursor(r.submitted_at, r.chapter_id)),
            |r| r,
        ))
    }

    /// What waits for the team of the site.
    pub async fn waiting_from_groups(&self, actor: &Actor) -> AppResult<Waiting> {
        actor.require(Permission::GroupsManage)?;
        let (chapters, suggestions, (requests, reports)) = tokio::try_join!(
            repos::groups::count_to_review(&self.db),
            repos::groups::count_suggestions(&self.db),
            repos::groups::count_requests(&self.db),
        )?;
        Ok(Waiting {
            chapters,
            suggestions,
            requests,
            reports,
        })
    }

    pub async fn reviews_of_chapters(&self, ids: &[Uuid]) -> AppResult<Vec<ChapterReview>> {
        Ok(repos::groups::reviews_of(&self.db, ids).await?)
    }

    /// Whether to look at what the group sends, and how much it may send.
    pub async fn set_group_limits(
        &self,
        actor: &Actor,
        id: Uuid,
        trusted: bool,
        max_megabytes: i32,
        max_chapters_day: i32,
    ) -> AppResult<ScanGroup> {
        actor.require(Permission::GroupsManage)?;
        let mut errs = domain::error::Validator::new();
        errs.check(
            (100..=100_000).contains(&max_megabytes),
            "maxMegabytes",
            "must be between 100 and 100000",
        );
        errs.check(
            (1..=500).contains(&max_chapters_day),
            "maxChaptersDay",
            "must be between 1 and 500",
        );
        errs.finish()?;
        let mut tx = self.db.begin().await?;
        let b = repos::groups::lock(&mut tx, id)
            .await?
            .ok_or(AppError::NotFound("group"))?;
        let bytes = i64::from(max_megabytes) * 1024 * 1024;
        let group =
            repos::groups::set_limits(&mut *tx, id, trusted, bytes, max_chapters_day).await?;
        let of = |g: &ScanGroup| json!({ "trusted": g.trusted, "maxBytes": g.max_bytes, "maxChaptersDay": g.max_chapters_day });
        let changes = domain::audit::diff(&of(&b), &of(&group));
        audit::record(
            &mut *tx,
            actor,
            "group.limits_changed",
            "group",
            Some(id),
            changes,
        )
        .await?;
        tx.commit().await?;
        Ok(group)
    }

    /// `(bytes used, chapters created in the last day)`, for its people and
    /// `groups.manage`.
    pub async fn group_usage(&self, actor: &Actor, group: Uuid) -> AppResult<Option<(i64, i64)>> {
        if !actor.works_in(group) && !actor.has(Permission::GroupsManage) {
            return Ok(None);
        }
        Ok(Some(repos::groups::usage(&self.db, group).await?))
    }

    // ----- suggested works ---------------------------------------------------------

    pub async fn suggest_work(
        &self,
        actor: &Actor,
        group: Uuid,
        title: &str,
        link: &str,
        note: &str,
    ) -> AppResult<WorkSuggestion> {
        let me = actor.require_user()?;
        if !actor.works_in(group) {
            return Err(AppError::Forbidden);
        }
        let (title, link, note) = (title.trim(), link.trim(), note.trim());
        let mut errs = domain::error::Validator::new();
        errs.add(validate_len("title", title, 1, 300));
        errs.add(validate_len("note", note, 0, 1000));
        errs.check(
            link.is_empty() || is_public_url(link),
            "link",
            "must be a complete https address",
        );
        errs.finish()?;
        let id = domain::new_id();
        let mut tx = self.db.begin().await?;
        lock_active(&mut tx, group).await?;
        let made = repos::groups::suggest(&mut *tx, id, group, me, (title, link, note), 10)
            .await?
            .ok_or_else(|| {
                AppError::Conflict("10 suggestions already wait for an answer".into())
            })?;
        tx.commit().await?;
        Ok(made)
    }

    /// The latest of a group, for its people and `groups.manage`.
    pub async fn group_suggestions(
        &self,
        actor: &Actor,
        group: Uuid,
    ) -> AppResult<Option<Vec<WorkSuggestion>>> {
        if !actor.works_in(group) && !actor.has(Permission::GroupsManage) {
            return Ok(None);
        }
        Ok(Some(repos::groups::suggestions_of(&self.db, group).await?))
    }

    pub async fn work_suggestions(&self, actor: &Actor) -> AppResult<Vec<WorkSuggestion>> {
        actor.require(Permission::GroupsManage)?;
        Ok(repos::groups::waiting_suggestions(&self.db).await?)
    }

    /// With a work, accepts it and lets the group translate it; without one,
    /// refuses, and needs to say why.
    pub async fn answer_work_suggestion(
        &self,
        actor: &Actor,
        id: Uuid,
        work: Option<Uuid>,
        answer: &str,
    ) -> AppResult<WorkSuggestion> {
        let me = actor.require(Permission::GroupsManage)?;
        let answer = answer.trim();
        validate_len("answer", answer, if work.is_some() { 0 } else { 5 }, 1000)?;
        let (status, kind) = match work {
            Some(_) => (
                SuggestionStatus::Accepted,
                NotificationKind::GroupWorkAccepted,
            ),
            None => (
                SuggestionStatus::Refused,
                NotificationKind::GroupWorkRefused,
            ),
        };
        if let Some(w) = work {
            let found = repos::works::find_by_id(&self.db, w).await?;
            found
                .filter(|w| w.deleted_at.is_none())
                .ok_or(AppError::NotFound("work"))?;
        }
        let mut tx = self.db.begin().await?;
        let (made, by) = repos::groups::answer_suggestion(&mut *tx, id, status, answer, work)
            .await?
            .ok_or_else(|| AppError::Conflict("it was already answered".into()))?;
        if let Some(w) = work {
            repos::groups::assign_works(&mut *tx, made.group_id, &[w], Some(me)).await?;
        }
        let people = repos::groups::to_warn(&mut *tx, made.group_id, by).await?;
        repos::groups::notify(
            &mut *tx,
            &people,
            Some(made.group_id),
            kind,
            &made.title,
            answer,
        )
        .await?;
        audit::record(
            &mut *tx,
            actor,
            "group.work_suggestion_answered",
            "group",
            Some(made.group_id),
            json!({ "title": made.title, "status": status, "workId": work, "answer": answer }),
        )
        .await?;
        tx.commit().await?;
        Ok(made)
    }

    // ----- readers -------------------------------------------------------------------

    /// A group readers see, for what they do with it.
    async fn open_group(&self, id: Uuid) -> AppResult<ScanGroup> {
        repos::groups::find(&self.db, id)
            .await?
            .filter(|g| g.status != GroupStatus::Suspended)
            .ok_or(AppError::NotFound("group"))
    }

    /// Who follows hears of every new chapter of the group.
    pub async fn follow_group(
        &self,
        actor: &Actor,
        id: Uuid,
        follow: bool,
    ) -> AppResult<ScanGroup> {
        let me = actor.require_user()?;
        let group = self.open_group(id).await?;
        repos::groups::set_follow(&self.db, id, me, follow).await?;
        Ok(group)
    }

    /// `(how many follow it, the viewer does)`.
    pub async fn group_followers(&self, actor: &Actor, id: Uuid) -> AppResult<(i64, bool)> {
        Ok(repos::groups::followers(&self.db, id, actor.user_id).await?)
    }

    /// Who chose to appear on the page of the group.
    pub async fn shown_members(&self, id: Uuid) -> AppResult<Vec<(String, GroupRole)>> {
        Ok(repos::groups::shown_members(&self.db, id).await?)
    }

    pub async fn report_group(
        &self,
        actor: &Actor,
        id: Uuid,
        reason: GroupReason,
        details: &str,
    ) -> AppResult<()> {
        let me = actor.require_user()?;
        let details = details.trim();
        validate_len("details", details, 0, 500)?;
        self.rate_limiter
            .hit(&format!("report:{me}"), policy::REPORTS_PER_USER)?;
        self.open_group(id).await?;
        repos::groups::report(&self.db, id, me, reason, details).await?;
        Ok(())
    }

    /// Open reports, the oldest first, without who made them.
    pub async fn group_reports(&self, actor: &Actor) -> AppResult<Vec<GroupReport>> {
        actor.require(Permission::GroupsManage)?;
        Ok(repos::groups::reports(&self.db).await?)
    }

    /// Active groups with takedowns that repeat.
    pub async fn groups_taken_down_again(&self, actor: &Actor) -> AppResult<Vec<ScanGroup>> {
        actor.require(Permission::GroupsManage)?;
        Ok(repos::groups::repeated(&self.db).await?)
    }

    /// Takedowns of the last year, for its people and `groups.manage`.
    pub async fn group_strikes(&self, actor: &Actor, id: Uuid) -> AppResult<Option<i64>> {
        if !actor.works_in(id) && !actor.has(Permission::GroupsManage) {
            return Ok(None);
        }
        Ok(Some(repos::groups::strikes(&self.db, id).await?))
    }

    /// Everything said of a group, and its takedowns, were seen to.
    pub async fn close_group_reports(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(Permission::GroupsManage)?;
        let mut tx = self.db.begin().await?;
        let count = repos::groups::close_reports(&mut *tx, id).await?;
        repos::groups::see_strikes(&mut *tx, id).await?;
        if count > 0 {
            audit::record(
                &mut *tx,
                actor,
                "group.reports_closed",
                "group",
                Some(id),
                json!({ "count": count }),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// What was read, for the people of the group and `groups.manage`.
    pub async fn group_stats(
        &self,
        actor: &Actor,
        id: Uuid,
        days: i32,
    ) -> AppResult<Option<GroupStats>> {
        if !actor.works_in(id) && !actor.has(Permission::GroupsManage) {
            return Ok(None);
        }
        let days = days.clamp(1, crate::stats::MAX_DAYS);
        let (by_day, chapters) = tokio::try_join!(
            repos::stats::days(&self.db, days, None, Some(id)),
            repos::stats::chapters(&self.db, days, None, Some(id), 50),
        )?;
        Ok(Some(GroupStats {
            days: by_day,
            chapters,
        }))
    }

    // ----- asking for a group ----------------------------------------------------------

    pub async fn open_group_requests(&self, actor: &Actor, open: bool) -> AppResult<()> {
        actor.require(Permission::GroupsManage)?;
        let mut tx = self.db.begin().await?;
        if repos::groups::open_requests(&mut *tx, open).await? {
            audit::record(
                &mut *tx,
                actor,
                "group.requests_toggled",
                "settings",
                None,
                json!({ "open": open }),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn request_group(
        &self,
        actor: &Actor,
        name: &str,
        link: &str,
        note: &str,
    ) -> AppResult<GroupRequest> {
        let me = actor.require_user()?;
        if !repos::groups::requests_open(&self.db).await? {
            return Err(AppError::NotFound("group requests"));
        }
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let (link, note) = (link.trim(), note.trim());
        let mut errs = domain::error::Validator::new();
        errs.add(validate_len("name", &name, 2, 80));
        errs.add(validate_len("note", note, 10, 1000));
        errs.check(
            link.is_empty() || is_public_url(link),
            "link",
            "must be a complete https address",
        );
        errs.finish()?;
        self.rate_limiter.hit(
            &format!("group-request:{me}"),
            policy::GROUP_REQUESTS_PER_USER,
        )?;
        repos::groups::request(&self.db, domain::new_id(), me, (&name, link, note))
            .await?
            .ok_or_else(|| AppError::Conflict("a request already waits for an answer".into()))
    }

    pub async fn my_group_request(&self, actor: &Actor) -> AppResult<Option<GroupRequest>> {
        match actor.user_id {
            Some(me) => Ok(repos::groups::latest_request(&self.db, me).await?),
            None => Ok(None),
        }
    }

    pub async fn group_requests(&self, actor: &Actor) -> AppResult<Vec<GroupRequest>> {
        actor.require(Permission::GroupsManage)?;
        Ok(repos::groups::waiting_requests(&self.db).await?)
    }

    /// Accepting makes the group, led by who asked. Refusing needs a reason.
    pub async fn answer_group_request(
        &self,
        actor: &Actor,
        id: Uuid,
        accept: bool,
        answer: &str,
    ) -> AppResult<Option<ScanGroup>> {
        let me = actor.require(Permission::GroupsManage)?;
        let answer = answer.trim();
        validate_len("answer", answer, if accept { 0 } else { 5 }, 1000)?;
        let status = if accept {
            SuggestionStatus::Accepted
        } else {
            SuggestionStatus::Refused
        };
        let mut tx = self.db.begin().await?;
        let asked = repos::groups::answer_request(&mut *tx, id, status, answer)
            .await?
            .ok_or_else(|| AppError::Conflict("it was already answered".into()))?;
        let to = [asked.user_id];
        if !accept {
            let kind = NotificationKind::GroupRefused;
            repos::groups::notify(&mut *tx, &to, None, kind, &asked.name, answer).await?;
            audit::record(
                &mut *tx,
                actor,
                "group.request_refused",
                "user",
                Some(asked.user_id),
                json!({ "name": asked.name, "answer": answer }),
            )
            .await?;
            tx.commit().await?;
            return Ok(None);
        }
        let mut draft = GroupDraft {
            slug: String::new(),
            name: asked.name.clone(),
            description: String::new(),
            links: Vec::new(),
            donation_url: String::new(),
        };
        draft.normalize_and_validate()?;
        let group = repos::groups::upsert(&mut *tx, domain::new_id(), &draft, Some(me))
            .await
            .map_err(taken)?;
        repos::groups::link_request(&mut *tx, id, group.id).await?;
        repos::groups::invite(&mut *tx, group.id, asked.user_id, GroupRole::Leader, me).await?;
        repos::groups::join(&mut *tx, group.id, asked.user_id).await?;
        let kind = NotificationKind::GroupCreated;
        repos::groups::notify(&mut *tx, &to, Some(group.id), kind, "", answer).await?;
        audit::record(
            &mut *tx,
            actor,
            "group.created",
            "group",
            Some(group.id),
            json!({ "name": group.name, "slug": group.slug, "askedBy": asked.user_id }),
        )
        .await?;
        tx.commit().await?;
        Ok(Some(group))
    }

    /// Replaces who is credited in the chapters; without groups, nobody is.
    /// Credit alone gives no access to the chapter.
    pub async fn credit_chapters(
        &self,
        actor: &Actor,
        chapters: &[Uuid],
        groups: &[Uuid],
    ) -> AppResult<Vec<Chapter>> {
        actor.require(Permission::GroupsManage)?;
        let mut unique = groups.to_vec();
        unique.sort();
        unique.dedup();
        if groups.len() > MAX_CREDITS || unique.len() != groups.len() {
            return Err(AppError::validation(
                "groupIds",
                &format!("choose up to {MAX_CREDITS} different groups"),
            ));
        }
        if chapters.is_empty() || chapters.len() > MAX_CREDITED_AT_ONCE {
            return Err(AppError::validation(
                "chapterIds",
                &format!("choose 1 to {MAX_CREDITED_AT_ONCE} chapters"),
            ));
        }
        let mut ids = chapters.to_vec();
        ids.sort();
        ids.dedup();
        let mut tx = self.db.begin().await?;
        let mut names = Vec::new();
        for id in groups {
            let g = repos::groups::find(&mut *tx, *id)
                .await?
                .ok_or(AppError::NotFound("group"))?;
            names.push(g.name);
        }
        if repos::groups::credit(&mut tx, &ids, groups).await? != ids.len() as u64 {
            return Err(AppError::NotFound("chapter"));
        }
        audit::record(
            &mut *tx,
            actor,
            "chapter.credited",
            "chapter",
            (ids.len() == 1).then(|| ids[0]),
            json!({ "chapterIds": ids, "groups": names }),
        )
        .await?;
        tx.commit().await?;
        self.chapters_by_ids(&ids).await
    }
}

/// The team of the site, or who leads the group.
fn require_lead(actor: &Actor, group: Uuid) -> AppResult<Uuid> {
    if actor.leads(group) {
        return actor.require_user();
    }
    actor.require(Permission::GroupsManage)
}

async fn lock_active(
    db: &mut infrastructure::db::PgConnection,
    group: Uuid,
) -> AppResult<ScanGroup> {
    let found = repos::groups::lock(db, group)
        .await?
        .ok_or(AppError::NotFound("group"))?;
    if found.status != GroupStatus::Active {
        return Err(AppError::Conflict("the group is not active".into()));
    }
    Ok(found)
}

/// Who leads the group and who sent the chapter hear what was decided.
pub(crate) async fn tell_group(
    db: &mut infrastructure::db::PgConnection,
    review: &ChapterReview,
    kind: NotificationKind,
    note: &str,
) -> AppResult<()> {
    let subject = repos::groups::chapter_subject(&mut *db, review.chapter_id).await?;
    let people = repos::groups::to_warn(&mut *db, review.group_id, review.submitted_by).await?;
    repos::groups::notify(
        &mut *db,
        &people,
        Some(review.group_id),
        kind,
        &subject,
        note,
    )
    .await?;
    Ok(())
}
