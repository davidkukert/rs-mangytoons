use async_graphql::{Context, Json, Object, ID};
use domain::audit::AuditLog;

use super::user::UserSummary;
use crate::{
    context::CtxExt,
    error::GqlResult,
    loaders::{load_err, UserKey},
    scalars::{id_of, DateTime},
};

/// An administrative change.
pub struct AuditLogNode(pub AuditLog);

#[Object(name = "AuditLog")]
impl AuditLogNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    /// e.g. `work.updated`, `user.role_assigned`.
    async fn action(&self) -> &str {
        &self.0.action
    }
    async fn entity_type(&self) -> &str {
        &self.0.entity_type
    }
    async fn entity_id(&self) -> Option<ID> {
        self.0.entity_id.map(id_of)
    }
    /// Changed fields as `{ field: { before, after } }` plus context.
    async fn changes(&self) -> Json<serde_json::Value> {
        Json(self.0.changes.clone())
    }
    async fn request_id(&self) -> Option<&str> {
        self.0.request_id.as_deref()
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn actor(&self, ctx: &Context<'_>) -> GqlResult<Option<UserSummary>> {
        let Some(id) = self.0.actor_id else {
            return Ok(None);
        };
        Ok(ctx
            .loaders()
            .users
            .load_one(UserKey(id))
            .await
            .map_err(load_err)?
            .map(UserSummary))
    }
}
