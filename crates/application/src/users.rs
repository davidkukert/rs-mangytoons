//! Profiles and user administration (status, sessions, roles, permissions).

use chrono::{DateTime, Utc};
use domain::{
    identity::{Role, User, UserStatus},
    permission::ADMIN_ROLE,
    validation::validate_len,
    Permission,
};
use infrastructure::repos::{self, users::UserQuery};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest},
    Actor, App, AppError, AppResult,
};

/// A user with their roles and effective permissions.
#[derive(Debug, Clone)]
pub struct UserProfile {
    pub user: User,
    pub roles: Vec<String>,
    /// What the account can do now: nothing in the panel while
    /// `needs_two_factor`.
    pub permissions: Vec<Permission>,
    /// The panel asks for two-step sign-in, and it isn't on yet.
    pub needs_two_factor: bool,
    /// The groups the person is in, or was invited to.
    pub groups: Vec<repos::groups::Membership>,
}

#[derive(Debug, Clone)]
pub struct RoleWithPermissions {
    pub role: Role,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct UserFilter {
    pub search: Option<String>,
    pub status: Option<UserStatus>,
    pub role_key: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct UserCursor(DateTime<Utc>, Uuid);

const MAX_PREFERENCES_BYTES: usize = 8 * 1024;

fn validate_role_key(key: &str) -> AppResult<()> {
    let ok =
        (2..=32).contains(&key.len()) && key.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    if ok {
        Ok(())
    } else {
        Err(AppError::validation("key", "2-32 lowercase letters or '_'"))
    }
}

fn validate_permissions(keys: &[String]) -> AppResult<Vec<String>> {
    let mut out = Vec::new();
    for k in keys {
        let p: Permission = k.parse().map_err(|_| {
            AppError::validation("permissions", &format!("unknown permission '{k}'"))
        })?;
        if !out.contains(&p.as_str().to_string()) {
            out.push(p.as_str().to_string());
        }
    }
    out.sort();
    Ok(out)
}

impl App {
    /// The authenticated user, or `None` for anonymous callers.
    pub async fn me(&self, actor: &Actor) -> AppResult<Option<UserProfile>> {
        match actor.user_id {
            None => Ok(None),
            Some(id) => self.load_profile(id).await,
        }
    }

    pub(crate) async fn load_profile(&self, id: Uuid) -> AppResult<Option<UserProfile>> {
        let Some(user) = repos::users::find_by_id(&self.db, id).await? else {
            return Ok(None);
        };
        let roles = repos::users::role_keys(&self.db, id).await?;
        let mut permissions = repos::users::permissions(&self.db, id).await?;
        permissions.sort_by_key(|p| p.as_str());
        let staff_without = repos::two_factor::is_missing(&self.db, id).await?;
        if staff_without {
            permissions.clear();
        }
        let groups = repos::groups::memberships(&self.db, id).await?;
        let needs_two_factor = staff_without || groups.iter().any(|m| m.needs_two_factor);
        Ok(Some(UserProfile {
            user,
            roles,
            permissions,
            needs_two_factor,
            groups,
        }))
    }

    pub async fn update_profile(
        &self,
        actor: &Actor,
        display_name: Option<String>,
        preferences: Option<serde_json::Value>,
    ) -> AppResult<UserProfile> {
        let user_id = actor.require_user()?;
        let display_name = display_name.map(|d| d.trim().to_string());
        if let Some(d) = &display_name {
            validate_len("displayName", d, 1, 64)?;
        }
        if let Some(p) = &preferences {
            if !p.is_object() {
                return Err(AppError::validation("preferences", "must be a JSON object"));
            }
            if p.to_string().len() > MAX_PREFERENCES_BYTES {
                return Err(AppError::validation("preferences", "too large (max 8 KiB)"));
            }
        }
        let banned = match display_name {
            Some(_) => Some(repos::comments::banned_words(&self.db).await?),
            None => None,
        };
        let mut tx = self.db.begin().await?;
        let before = repos::users::find_by_id(&mut *tx, user_id)
            .await?
            .ok_or(AppError::Unauthenticated)?;
        repos::users::update_profile(
            &mut *tx,
            user_id,
            display_name.as_deref(),
            preferences.as_ref(),
        )
        .await?;
        if let (Some(name), Some(banned)) = (&display_name, banned) {
            if *name != before.display_name {
                self.recheck_profile(&mut tx, user_id, &banned).await?;
            }
        }
        tx.commit().await?;
        self.load_profile(user_id)
            .await?
            .ok_or(AppError::Unauthenticated)
    }

    // ----- administration -------------------------------------------------

    pub async fn list_users(
        &self,
        actor: &Actor,
        filter: UserFilter,
        page: PageRequest,
    ) -> AppResult<Page<User>> {
        actor.require(Permission::UsersRead)?;
        let size = page.size()?;
        let q = UserQuery {
            search: filter.search,
            status: filter.status,
            role_key: filter.role_key,
            after: page.cursor::<UserCursor>()?.map(|c| (c.0, c.1)),
            limit: size + 1,
        };
        // the page and the total are independent: one round trip of latency
        let mut count_q = q.clone();
        count_q.after = None;
        let (rows, total) = tokio::try_join!(
            repos::users::search(&self.db, &q),
            repos::users::count(&self.db, &count_q),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |u| encode_cursor(&UserCursor(u.created_at, u.id)),
            |u| u,
        ))
    }

    pub async fn get_user(&self, actor: &Actor, id: Uuid) -> AppResult<Option<UserProfile>> {
        if actor.user_id != Some(id) {
            actor.require(Permission::UsersRead)?;
        }
        self.load_profile(id).await
    }

    /// Batch loader for user summaries (e.g. audit log actors).
    pub async fn users_by_ids(&self, ids: &[Uuid]) -> AppResult<Vec<User>> {
        Ok(repos::users::find_many(&self.db, ids).await?)
    }

    /// Guards against privilege escalation: only role managers may act on
    /// accounts that themselves have administrative access.
    pub(crate) async fn ensure_can_manage(&self, actor: &Actor, target: Uuid) -> AppResult<Uuid> {
        let me = actor.require(Permission::UsersManage)?;
        if me == target {
            return Err(AppError::Conflict(
                "you cannot change your own account this way".into(),
            ));
        }
        let target_perms = repos::users::permissions(&self.db, target).await?;
        if target_perms.contains(&Permission::AdminAccess) && !actor.has(Permission::RolesManage) {
            return Err(AppError::Forbidden);
        }
        Ok(me)
    }

    pub async fn update_user_status(
        &self,
        actor: &Actor,
        user_id: Uuid,
        status: UserStatus,
        reason: Option<String>,
    ) -> AppResult<UserProfile> {
        self.ensure_can_manage(actor, user_id).await?;
        let before = repos::users::find_by_id(&self.db, user_id)
            .await?
            .ok_or(AppError::NotFound("user"))?;
        let reason = reason.map(|r| r.trim().chars().take(500).collect::<String>());
        let mut tx = self.db.begin().await?;
        repos::users::set_status(&mut *tx, user_id, status).await?;
        let mut revoked = 0;
        if !status.can_sign_in() {
            revoked = repos::sessions::revoke_all(&mut *tx, user_id, None).await?;
        }
        audit::record(
            &mut *tx,
            actor,
            "user.status_changed",
            "user",
            Some(user_id),
            json!({ "status": { "before": before.status, "after": status }, "reason": reason, "revokedSessions": revoked }),
        )
        .await?;
        tx.commit().await?;
        self.load_profile(user_id)
            .await?
            .ok_or(AppError::NotFound("user"))
    }

    pub async fn revoke_user_sessions(&self, actor: &Actor, user_id: Uuid) -> AppResult<u64> {
        self.ensure_can_manage(actor, user_id).await?;
        let mut tx = self.db.begin().await?;
        let n = repos::sessions::revoke_all(&mut *tx, user_id, None).await?;
        audit::record(
            &mut *tx,
            actor,
            "user.sessions_revoked",
            "user",
            Some(user_id),
            json!({ "count": n }),
        )
        .await?;
        tx.commit().await?;
        Ok(n)
    }

    pub async fn user_sessions(
        &self,
        actor: &Actor,
        user_id: Uuid,
    ) -> AppResult<Vec<domain::identity::Session>> {
        actor.require(Permission::UsersRead)?;
        Ok(repos::sessions::list_active(&self.db, user_id).await?)
    }

    pub async fn user_security_events(
        &self,
        actor: &Actor,
        user_id: Uuid,
        limit: i64,
    ) -> AppResult<Vec<repos::security_events::SecurityEventRow>> {
        actor.require(Permission::UsersRead)?;
        Ok(repos::security_events::list_for_user(&self.db, user_id, limit.clamp(1, 100)).await?)
    }

    // ----- roles & permissions --------------------------------------------

    pub async fn list_roles(&self, actor: &Actor) -> AppResult<Vec<RoleWithPermissions>> {
        if !actor.has(Permission::RolesManage) {
            actor.require(Permission::UsersRead)?;
        }
        let roles = repos::roles::list(&self.db).await?;
        let mut out = Vec::with_capacity(roles.len());
        for role in roles {
            let permissions = repos::roles::permissions_of(&self.db, role.id).await?;
            out.push(RoleWithPermissions { role, permissions });
        }
        Ok(out)
    }

    pub async fn list_permissions(&self, actor: &Actor) -> AppResult<Vec<(String, String)>> {
        actor.require(Permission::AdminAccess)?;
        Ok(repos::roles::all_permissions(&self.db).await?)
    }

    pub async fn create_role(
        &self,
        actor: &Actor,
        key: &str,
        name: &str,
        description: &str,
        permissions: &[String],
    ) -> AppResult<RoleWithPermissions> {
        actor.require(Permission::RolesManage)?;
        validate_role_key(key)?;
        validate_len("name", name, 1, 64)?;
        validate_len("description", description, 0, 500)?;
        let perms = validate_permissions(permissions)?;
        let mut tx = self.db.begin().await?;
        let role = repos::roles::insert(&mut *tx, key, name.trim(), description.trim()).await?;
        repos::roles::set_permissions(&mut tx, role.id, &perms).await?;
        audit::record(
            &mut *tx,
            actor,
            "role.created",
            "role",
            Some(role.id),
            json!({ "key": key, "permissions": perms }),
        )
        .await?;
        tx.commit().await?;
        Ok(RoleWithPermissions {
            role,
            permissions: perms,
        })
    }

    pub async fn update_role(
        &self,
        actor: &Actor,
        role_id: Uuid,
        name: &str,
        description: &str,
        permissions: &[String],
    ) -> AppResult<RoleWithPermissions> {
        actor.require(Permission::RolesManage)?;
        validate_len("name", name, 1, 64)?;
        validate_len("description", description, 0, 500)?;
        let perms = validate_permissions(permissions)?;
        let role = repos::roles::find_by_id(&self.db, role_id)
            .await?
            .ok_or(AppError::NotFound("role"))?;
        let before = repos::roles::permissions_of(&self.db, role_id).await?;
        let mut tx = self.db.begin().await?;
        let updated =
            repos::roles::update(&mut *tx, role_id, name.trim(), description.trim()).await?;
        // The admin role always keeps every permission (prevents lock-out).
        let perms = if role.key == ADMIN_ROLE {
            before.clone()
        } else {
            perms
        };
        repos::roles::set_permissions(&mut tx, role_id, &perms).await?;
        audit::record(
            &mut *tx,
            actor,
            "role.updated",
            "role",
            Some(role_id),
            json!({
                "name": { "before": role.name, "after": updated.name },
                "permissions": { "before": before, "after": perms },
            }),
        )
        .await?;
        tx.commit().await?;
        Ok(RoleWithPermissions {
            role: updated,
            permissions: perms,
        })
    }

    pub async fn delete_role(&self, actor: &Actor, role_id: Uuid) -> AppResult<bool> {
        actor.require(Permission::RolesManage)?;
        let role = repos::roles::find_by_id(&self.db, role_id)
            .await?
            .ok_or(AppError::NotFound("role"))?;
        if role.is_system {
            return Err(AppError::Conflict("system roles cannot be deleted".into()));
        }
        let mut tx = self.db.begin().await?;
        repos::roles::delete(&mut *tx, role_id).await?;
        audit::record(
            &mut *tx,
            actor,
            "role.deleted",
            "role",
            Some(role_id),
            json!({ "key": role.key }),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn assign_role(
        &self,
        actor: &Actor,
        user_id: Uuid,
        role_key: &str,
    ) -> AppResult<UserProfile> {
        actor.require(Permission::RolesManage)?;
        let role = repos::roles::find_by_key(&self.db, role_key)
            .await?
            .ok_or(AppError::NotFound("role"))?;
        repos::users::find_by_id(&self.db, user_id)
            .await?
            .ok_or(AppError::NotFound("user"))?;
        let mut tx = self.db.begin().await?;
        if repos::roles::assign(&mut *tx, user_id, role.id, actor.user_id).await? {
            audit::record(
                &mut *tx,
                actor,
                "user.role_assigned",
                "user",
                Some(user_id),
                json!({ "role": role.key }),
            )
            .await?;
        }
        tx.commit().await?;
        self.load_profile(user_id)
            .await?
            .ok_or(AppError::NotFound("user"))
    }

    pub async fn remove_role(
        &self,
        actor: &Actor,
        user_id: Uuid,
        role_key: &str,
    ) -> AppResult<UserProfile> {
        actor.require(Permission::RolesManage)?;
        let role = repos::roles::find_by_key(&self.db, role_key)
            .await?
            .ok_or(AppError::NotFound("role"))?;
        let mut tx = self.db.begin().await?;
        if role.key == ADMIN_ROLE
            && repos::roles::active_member_count(&mut *tx, role.id).await? <= 1
        {
            return Err(AppError::Conflict(
                "cannot remove the last administrator".into(),
            ));
        }
        if repos::roles::unassign(&mut *tx, user_id, role.id).await? {
            audit::record(
                &mut *tx,
                actor,
                "user.role_removed",
                "user",
                Some(user_id),
                json!({ "role": role.key }),
            )
            .await?;
        }
        tx.commit().await?;
        self.load_profile(user_id)
            .await?
            .ok_or(AppError::NotFound("user"))
    }
}

impl App {
    /// Batch loader: role keys per user.
    pub async fn roles_for_users(
        &self,
        ids: &[Uuid],
    ) -> AppResult<std::collections::HashMap<Uuid, Vec<String>>> {
        Ok(repos::users::role_keys_for(&self.db, ids).await?)
    }
}
