use application::{
    groups::Membership,
    users::{RoleWithPermissions, UserProfile},
};
use async_graphql::{Context, Json, Object, SimpleObject, ID};
use domain::{identity::User, Permission};

use super::{enums::UserStatus, group::GroupMembershipNode};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{load_err, UserRolesKey},
    scalars::{id_of, DateTime},
};

/// A user account as seen by the user themself or by administrators.
/// Sensitive data (password hash, tokens) is never exposed.
pub struct UserNode {
    pub user: User,
    pub permissions: Option<Vec<Permission>>,
    pub roles: Option<Vec<String>>,
    pub needs_two_factor: bool,
    pub groups: Option<Vec<Membership>>,
}

impl From<UserProfile> for UserNode {
    fn from(p: UserProfile) -> Self {
        Self {
            user: p.user,
            permissions: Some(p.permissions),
            roles: Some(p.roles),
            needs_two_factor: p.needs_two_factor,
            groups: Some(p.groups),
        }
    }
}

impl From<User> for UserNode {
    fn from(user: User) -> Self {
        Self {
            user,
            permissions: None,
            roles: None,
            needs_two_factor: false,
            groups: None,
        }
    }
}

#[Object(name = "User")]
impl UserNode {
    async fn id(&self) -> ID {
        id_of(self.user.id)
    }
    async fn email(&self) -> &str {
        &self.user.email
    }
    async fn username(&self) -> &str {
        &self.user.username
    }
    async fn display_name(&self) -> &str {
        &self.user.display_name
    }
    /// Translation groups the user is in or was invited to. Empty for anyone
    /// but the user.
    async fn groups(&self) -> Vec<GroupMembershipNode> {
        let list = self.groups.iter().flatten();
        list.cloned().map(GroupMembershipNode).collect()
    }
    async fn status(&self) -> UserStatus {
        self.user.status.into()
    }
    /// Reader preferences (theme, reading mode...). Free-form JSON object.
    async fn preferences(&self) -> Json<serde_json::Value> {
        Json(self.user.preferences.clone())
    }
    async fn roles(&self, ctx: &Context<'_>) -> GqlResult<Vec<String>> {
        if let Some(r) = &self.roles {
            return Ok(r.clone());
        }
        Ok(ctx
            .loaders()
            .users
            .load_one(UserRolesKey(self.user.id))
            .await
            .map_err(load_err)?
            .unwrap_or_default())
    }
    /// Effective permission keys, e.g. `works.manage`.
    async fn permissions(&self, ctx: &Context<'_>) -> GqlResult<Vec<&'static str>> {
        let perms = match &self.permissions {
            Some(p) => p.clone(),
            None => ctx
                .app()
                .get_user(ctx.actor(), self.user.id)
                .await
                .gql()?
                .map(|p| p.permissions)
                .unwrap_or_default(),
        };
        Ok(perms.iter().map(|p| p.as_str()).collect())
    }
    /// Gets suggestions made from what they read. On until turned off.
    async fn recommendations_enabled(&self) -> bool {
        self.user.recommendations_enabled()
    }
    /// The panel asks for two-step sign-in and this account hasn't turned it
    /// on: until then, it has no permissions.
    async fn needs_two_factor(&self) -> bool {
        self.needs_two_factor
    }
    /// Signs in with two steps. Of other people: requires `users.read`.
    async fn two_factor_enabled(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app()
            .two_factor_enabled(ctx.actor(), self.user.id)
            .await
            .gql()
    }
    async fn created_at(&self) -> DateTime {
        self.user.created_at
    }
    async fn last_login_at(&self) -> Option<DateTime> {
        self.user.last_login_at
    }
    /// Administrative: live sessions of this user (requires `users.read`).
    async fn sessions(&self, ctx: &Context<'_>) -> GqlResult<Vec<SessionNode>> {
        let list = ctx
            .app()
            .user_sessions(ctx.actor(), self.user.id)
            .await
            .gql()?;
        let current = ctx.actor().session_id;
        Ok(list
            .into_iter()
            .map(|s| SessionNode::new(s, current))
            .collect())
    }
    /// Administrative: recent security events (requires `users.read`).
    async fn security_events(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 20)] limit: i32,
    ) -> GqlResult<Vec<SecurityEventNode>> {
        let list = ctx
            .app()
            .user_security_events(ctx.actor(), self.user.id, limit as i64)
            .await
            .gql()?;
        Ok(list
            .into_iter()
            .map(|e| SecurityEventNode {
                id: id_of(e.id),
                kind: e.kind,
                ip: e.ip,
                user_agent: e.user_agent,
                details: Json(e.details),
                created_at: e.created_at,
            })
            .collect())
    }
}

/// Public, non-sensitive view of a user (e.g. audit actor).
pub struct UserSummary(pub User);

#[Object]
impl UserSummary {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn username(&self) -> &str {
        &self.0.username
    }
    async fn display_name(&self) -> &str {
        &self.0.display_name
    }
}

#[derive(SimpleObject)]
#[graphql(name = "Session")]
pub struct SessionNode {
    pub id: ID,
    pub created_at: DateTime,
    pub last_used_at: DateTime,
    pub expires_at: DateTime,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    /// Whether this is the session making the request.
    pub current: bool,
}

impl SessionNode {
    pub fn new(s: domain::identity::Session, current: Option<uuid::Uuid>) -> Self {
        Self {
            id: id_of(s.id),
            created_at: s.created_at,
            last_used_at: s.last_used_at,
            expires_at: s.refresh_expires_at,
            user_agent: s.user_agent,
            ip: s.ip,
            current: current == Some(s.id),
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "SecurityEvent")]
pub struct SecurityEventNode {
    pub id: ID,
    pub kind: String,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub details: Json<serde_json::Value>,
    pub created_at: DateTime,
}

#[derive(SimpleObject)]
#[graphql(name = "Role")]
pub struct RoleNode {
    pub id: ID,
    pub key: String,
    pub name: String,
    pub description: String,
    pub is_system: bool,
    pub permissions: Vec<String>,
}

impl From<RoleWithPermissions> for RoleNode {
    fn from(r: RoleWithPermissions) -> Self {
        Self {
            id: id_of(r.role.id),
            key: r.role.key,
            name: r.role.name,
            description: r.role.description,
            is_system: r.role.is_system,
            permissions: r.permissions,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "Permission")]
pub struct PermissionNode {
    pub key: String,
    pub description: String,
}

/// Tokens returned by `register`, `login` and `refreshToken`.
#[derive(SimpleObject)]
pub struct AuthPayload {
    pub access_token: String,
    pub refresh_token: String,
    pub access_token_expires_at: DateTime,
    pub refresh_token_expires_at: DateTime,
    pub user: UserNode,
}

impl From<application::auth::AuthSession> for AuthPayload {
    fn from(s: application::auth::AuthSession) -> Self {
        Self {
            access_token: s.tokens.access_token,
            refresh_token: s.tokens.refresh_token,
            access_token_expires_at: s.tokens.access_expires_at,
            refresh_token_expires_at: s.tokens.refresh_expires_at,
            user: s.profile.into(),
        }
    }
}
