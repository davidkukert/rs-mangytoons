//! Groups that translate: who they are and what they are credited for.

use std::collections::HashMap;

use domain::{
    content::{Chapter, MediaKind},
    group::{GroupDraft, GroupRole, GroupStatus, ScanGroup, MAX_CREDITS, MAX_MEMBERS},
    notification::NotificationKind,
    validation::validate_len,
    Permission,
};
use infrastructure::repos;
pub use infrastructure::repos::groups::{Member, Membership};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    content::UploadFile,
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

impl App {
    /// By name. Readers see the active and the closed ones; asking for a
    /// status requires `groups.manage`.
    pub async fn list_groups(
        &self,
        actor: &Actor,
        search: &str,
        status: Option<GroupStatus>,
        page: PageRequest,
    ) -> AppResult<Page<ScanGroup>> {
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
            repos::groups::list(&self.db, search, &statuses, after, size + 1),
            repos::groups::count(&self.db, search, &statuses),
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
        repos::groups::notify(&mut *tx, &[user], group, kind, "", "").await?;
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
        audit::record(
            &mut *tx,
            actor,
            "group.status_changed",
            "group",
            Some(id),
            json!({ "name": group.name, "status": { "before": before.status, "after": status }, "note": note }),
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
        let mut prepared = self.prepare_uploads(vec![file], &format!("groups/{id}/logo"))?;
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
