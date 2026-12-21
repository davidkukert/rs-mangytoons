use domain::{identity::User, Permission};
use infrastructure::repos;
use uuid::Uuid;

use crate::{Actor, App, AppResult};

/// A user with their roles and effective permissions.
#[derive(Debug, Clone)]
pub struct UserProfile {
    pub user: User,
    pub roles: Vec<String>,
    pub permissions: Vec<Permission>,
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
        Ok(Some(UserProfile {
            user,
            roles,
            permissions,
        }))
    }
}
