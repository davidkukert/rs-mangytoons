use application::users::UserProfile;
use async_graphql::{Json, Object, ID};

use super::enums::UserStatus;
use crate::scalars::{id_of, DateTime};

/// A user account. Sensitive data (password hash, tokens) is never exposed.
pub struct UserNode(pub UserProfile);

#[Object(name = "User")]
impl UserNode {
    async fn id(&self) -> ID {
        id_of(self.0.user.id)
    }
    async fn email(&self) -> &str {
        &self.0.user.email
    }
    async fn username(&self) -> &str {
        &self.0.user.username
    }
    async fn display_name(&self) -> &str {
        &self.0.user.display_name
    }
    async fn status(&self) -> UserStatus {
        self.0.user.status.into()
    }
    /// Reader preferences (theme, reading mode...). Free-form JSON object.
    async fn preferences(&self) -> Json<serde_json::Value> {
        Json(self.0.user.preferences.clone())
    }
    async fn roles(&self) -> &[String] {
        &self.0.roles
    }
    /// Effective permission keys, e.g. `works.manage`.
    async fn permissions(&self) -> Vec<&'static str> {
        self.0.permissions.iter().map(|p| p.as_str()).collect()
    }
    async fn created_at(&self) -> DateTime {
        self.0.user.created_at
    }
    async fn last_login_at(&self) -> Option<DateTime> {
        self.0.user.last_login_at
    }
}
