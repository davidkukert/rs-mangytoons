use application::{audit::AuditFilter, users::UserFilter, PageRequest};
use async_graphql::{Context, InputObject, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::parse_id,
    types::{
        audit::AuditLogNode,
        enums::UserStatus,
        pagination::Connection,
        user::{PermissionNode, RoleNode, UserNode},
    },
};

#[derive(InputObject, Default)]
pub struct UserFilterInput {
    /// Matches e-mail, username or display name.
    #[graphql(validator(max_length = 100))]
    pub search: Option<String>,
    pub status: Option<UserStatus>,
    #[graphql(validator(max_length = 32))]
    pub role: Option<String>,
}

#[derive(InputObject, Default)]
pub struct AuditFilterInput {
    #[graphql(validator(max_length = 40))]
    pub entity_type: Option<String>,
    pub entity_id: Option<ID>,
    pub actor_id: Option<ID>,
    #[graphql(validator(max_length = 60))]
    pub action: Option<String>,
}

#[derive(InputObject)]
pub struct RoleInput {
    #[graphql(validator(max_length = 64))]
    pub name: String,
    #[graphql(default, validator(max_length = 500))]
    pub description: String,
    #[graphql(validator(max_items = 50))]
    pub permissions: Vec<String>,
}

#[derive(Default)]
pub struct AdminQuery;

#[Object]
impl AdminQuery {
    /// Requires `users.read`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn users(
        &self,
        ctx: &Context<'_>,
        filter: Option<UserFilterInput>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<UserNode>> {
        let f = filter.unwrap_or_default();
        let page = ctx
            .app()
            .list_users(
                ctx.actor(),
                UserFilter {
                    search: f.search,
                    status: f.status.map(Into::into),
                    role_key: f.role,
                },
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, UserNode::from))
    }

    /// Requires `users.read` (or being that user).
    async fn user(&self, ctx: &Context<'_>, id: ID) -> GqlResult<Option<UserNode>> {
        Ok(ctx
            .app()
            .get_user(ctx.actor(), parse_id(&id, "id")?)
            .await
            .gql()?
            .map(Into::into))
    }

    /// Requires `users.read` or `roles.manage`.
    async fn roles(&self, ctx: &Context<'_>) -> GqlResult<Vec<RoleNode>> {
        Ok(ctx
            .app()
            .list_roles(ctx.actor())
            .await
            .gql()?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Permission catalogue. Requires `admin.access`.
    async fn permissions(&self, ctx: &Context<'_>) -> GqlResult<Vec<PermissionNode>> {
        Ok(ctx
            .app()
            .list_permissions(ctx.actor())
            .await
            .gql()?
            .into_iter()
            .map(|(key, description)| PermissionNode { key, description })
            .collect())
    }

    /// Audit trail, newest first. Requires `audit.read`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn audit_logs(
        &self,
        ctx: &Context<'_>,
        filter: Option<AuditFilterInput>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<AuditLogNode>> {
        let f = filter.unwrap_or_default();
        let filter = AuditFilter {
            entity_type: f.entity_type,
            entity_id: f
                .entity_id
                .as_ref()
                .map(|i| parse_id(i, "entityId"))
                .transpose()?,
            actor_id: f
                .actor_id
                .as_ref()
                .map(|i| parse_id(i, "actorId"))
                .transpose()?,
            action: f.action,
        };
        let page = ctx
            .app()
            .audit_logs(ctx.actor(), filter, PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, AuditLogNode))
    }
}

#[derive(Default)]
pub struct AdminMutation;

#[Object]
impl AdminMutation {
    /// Activates, suspends or bans an account (requires `users.manage`).
    /// Suspending or banning ends all of the user's sessions.
    async fn update_user_status(
        &self,
        ctx: &Context<'_>,
        user_id: ID,
        status: UserStatus,
        #[graphql(validator(max_length = 500))] reason: Option<String>,
    ) -> GqlResult<UserNode> {
        let p = ctx
            .app()
            .update_user_status(
                ctx.actor(),
                parse_id(&user_id, "userId")?,
                status.into(),
                reason,
            )
            .await
            .gql()?;
        Ok(p.into())
    }

    /// Ends every session of a user (requires `users.manage`).
    async fn revoke_user_sessions(&self, ctx: &Context<'_>, user_id: ID) -> GqlResult<i32> {
        Ok(ctx
            .app()
            .revoke_user_sessions(ctx.actor(), parse_id(&user_id, "userId")?)
            .await
            .gql()? as i32)
    }

    /// Requires `roles.manage`.
    async fn assign_role(
        &self,
        ctx: &Context<'_>,
        user_id: ID,
        #[graphql(validator(max_length = 32))] role: String,
    ) -> GqlResult<UserNode> {
        Ok(ctx
            .app()
            .assign_role(ctx.actor(), parse_id(&user_id, "userId")?, &role)
            .await
            .gql()?
            .into())
    }

    /// Requires `roles.manage`. The last administrator cannot be removed.
    async fn remove_role(
        &self,
        ctx: &Context<'_>,
        user_id: ID,
        #[graphql(validator(max_length = 32))] role: String,
    ) -> GqlResult<UserNode> {
        Ok(ctx
            .app()
            .remove_role(ctx.actor(), parse_id(&user_id, "userId")?, &role)
            .await
            .gql()?
            .into())
    }

    async fn create_role(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 32))] key: String,
        input: RoleInput,
    ) -> GqlResult<RoleNode> {
        Ok(ctx
            .app()
            .create_role(
                ctx.actor(),
                &key,
                &input.name,
                &input.description,
                &input.permissions,
            )
            .await
            .gql()?
            .into())
    }

    /// The `admin` role always keeps every permission.
    async fn update_role(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: RoleInput,
    ) -> GqlResult<RoleNode> {
        Ok(ctx
            .app()
            .update_role(
                ctx.actor(),
                parse_id(&id, "id")?,
                &input.name,
                &input.description,
                &input.permissions,
            )
            .await
            .gql()?
            .into())
    }

    /// Deletes a custom (non-system) role.
    async fn delete_role(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        ctx.app()
            .delete_role(ctx.actor(), parse_id(&id, "id")?)
            .await
            .gql()
    }
}
