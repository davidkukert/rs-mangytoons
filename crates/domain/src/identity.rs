use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

text_enum! {
    pub enum UserStatus {
        Active => "active",
        Suspended => "suspended",
        Banned => "banned",
    }
}

impl UserStatus {
    pub fn can_sign_in(self) -> bool {
        self == UserStatus::Active
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    pub display_name: String,
    #[serde(skip)]
    pub password_hash: String,
    pub status: UserStatus,
    pub preferences: serde_json::Value,
    pub last_login_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub deleted_at: Option<Timestamp>,
}

impl User {
    /// On until the person turns it off.
    pub fn recommendations_enabled(&self) -> bool {
        self.preferences["recommendations"] != serde_json::Value::Bool(false)
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Role {
    pub id: Uuid,
    pub key: String,
    pub name: String,
    pub description: String,
    pub is_system: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Session {
    pub id: Uuid,
    pub user_id: Uuid,
    pub access_expires_at: Timestamp,
    pub refresh_expires_at: Timestamp,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    pub created_at: Timestamp,
    pub last_used_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
}

text_enum! {
    /// Security relevant events recorded in `security_events`.
    pub enum SecurityEventKind {
        Registered => "registered",
        LoginSucceeded => "login_succeeded",
        LoginFailed => "login_failed",
        LoginBlocked => "login_blocked",
        Logout => "logout",
        SessionRefreshed => "session_refreshed",
        SessionRevoked => "session_revoked",
        RefreshTokenReused => "refresh_token_reused",
        PasswordResetRequested => "password_reset_requested",
        PasswordResetCompleted => "password_reset_completed",
        PasswordChanged => "password_changed",
        AccountDeleted => "account_deleted",
        TwoFactorEnabled => "two_factor_enabled",
        TwoFactorDisabled => "two_factor_disabled",
        RecoveryCodeUsed => "recovery_code_used",
        RecoveryCodesRenewed => "recovery_codes_renewed",
        NewDevice => "new_device",
        RateLimited => "rate_limited",
        PermissionDenied => "permission_denied",
    }
}
