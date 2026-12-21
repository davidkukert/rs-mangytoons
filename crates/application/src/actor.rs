use std::collections::HashSet;

use domain::Permission;
use uuid::Uuid;

use crate::{AppError, AppResult};

/// Who is performing an operation, plus request metadata for auditing.
#[derive(Debug, Clone, Default)]
pub struct Actor {
    pub user_id: Option<Uuid>,
    pub session_id: Option<Uuid>,
    pub permissions: HashSet<Permission>,
    pub request_id: Option<String>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

impl Actor {
    pub fn anonymous() -> Self {
        Self::default()
    }

    pub fn is_authenticated(&self) -> bool {
        self.user_id.is_some()
    }

    pub fn has(&self, permission: Permission) -> bool {
        self.user_id.is_some() && self.permissions.contains(&permission)
    }

    /// Returns the user id or `Unauthenticated`.
    pub fn require_user(&self) -> AppResult<Uuid> {
        self.user_id.ok_or(AppError::Unauthenticated)
    }

    /// Requires an authenticated user holding `permission`.
    pub fn require(&self, permission: Permission) -> AppResult<Uuid> {
        let user = self.require_user()?;
        if self.permissions.contains(&permission) {
            Ok(user)
        } else {
            tracing::warn!(user_id = %user, permission = permission.as_str(), "permission denied");
            Err(AppError::Forbidden)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anonymous_has_no_permissions() {
        let a = Actor::anonymous();
        assert!(!a.has(Permission::WorksManage));
        assert!(matches!(
            a.require(Permission::WorksManage),
            Err(AppError::Unauthenticated)
        ));
    }

    #[test]
    fn user_without_permission_is_forbidden() {
        let a = Actor {
            user_id: Some(Uuid::nil()),
            ..Default::default()
        };
        assert!(matches!(
            a.require(Permission::WorksManage),
            Err(AppError::Forbidden)
        ));
        let mut b = a.clone();
        b.permissions.insert(Permission::WorksManage);
        assert!(b.require(Permission::WorksManage).is_ok());
    }
}
