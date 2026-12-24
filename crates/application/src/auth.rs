//! Accounts and sessions: registration, login, refresh, logout, password
//! reset and authentication of access tokens.

use chrono::{DateTime, Utc};
use domain::{
    identity::SecurityEventKind,
    permission::DEFAULT_ROLE,
    validation::{
        normalize_email, validate_email, validate_len, validate_password, validate_username,
    },
};
use infrastructure::{
    crypto,
    mailer::Email,
    repos::{self, security_events::NewSecurityEvent, sessions::NewSession, users::NewUser},
};
use uuid::Uuid;

use crate::{audit, rate_limit::policy, users::UserProfile, Actor, App, AppError, AppResult};

pub const ACCESS_PREFIX: &str = "mta";
pub const REFRESH_PREFIX: &str = "mtr";
const RESET_PREFIX: &str = "mtp";

/// A rotated refresh token presented again within this window is treated as
/// two tabs renewing at once (rejected, nothing revoked); later, as a leaked
/// token (the whole session is revoked).
pub const REFRESH_REUSE_GRACE: chrono::Duration = chrono::Duration::seconds(30);

#[derive(Debug, Clone)]
pub struct RegisterInput {
    pub email: String,
    pub username: String,
    pub display_name: Option<String>,
    pub password: String,
    /// Random name that the app keeps in the device.
    pub device: Option<String>,
}

#[derive(Clone, Default)]
pub struct Credentials {
    pub login: String,
    pub password: String,
    /// From the authenticator app, or a recovery code.
    pub code: Option<String>,
    pub device: Option<String>,
}

/// Tokens issued to a client. Never log these values.
#[derive(Clone)]
pub struct AuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub access_expires_at: DateTime<Utc>,
    pub refresh_expires_at: DateTime<Utc>,
}

impl std::fmt::Debug for AuthTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthTokens")
            .field("access_expires_at", &self.access_expires_at)
            .field("refresh_expires_at", &self.refresh_expires_at)
            .finish_non_exhaustive()
    }
}

pub struct AuthSession {
    pub tokens: AuthTokens,
    pub profile: UserProfile,
}

/// Why a presented access token was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenProblem {
    Invalid,
    Expired,
}

pub(crate) fn ip_key(actor: &Actor) -> &str {
    actor.ip.as_deref().unwrap_or("unknown")
}

impl App {
    fn new_tokens(&self) -> (AuthTokens, Vec<u8>, Vec<u8>) {
        let now = Utc::now();
        let tokens = AuthTokens {
            access_token: crypto::generate_token(ACCESS_PREFIX),
            refresh_token: crypto::generate_token(REFRESH_PREFIX),
            access_expires_at: now + self.settings.access_token_ttl,
            refresh_expires_at: now + self.settings.refresh_token_ttl,
        };
        let a = crypto::token_hash(&tokens.access_token);
        let r = crypto::token_hash(&tokens.refresh_token);
        (tokens, a, r)
    }

    async fn open_session(&self, actor: &Actor, user_id: Uuid) -> AppResult<AuthTokens> {
        let (tokens, access_hash, refresh_hash) = self.new_tokens();
        repos::sessions::insert(
            &self.db,
            &NewSession {
                id: domain::new_id(),
                user_id,
                access_hash: &access_hash,
                refresh_hash: &refresh_hash,
                access_expires_at: tokens.access_expires_at,
                refresh_expires_at: tokens.refresh_expires_at,
                user_agent: actor.user_agent.as_deref(),
                ip: actor.ip.as_deref(),
            },
        )
        .await?;
        Ok(tokens)
    }

    /// Records a security event; failures are logged but never block the flow.
    pub(crate) async fn security_event(
        &self,
        kind: SecurityEventKind,
        user_id: Option<Uuid>,
        actor: &Actor,
        details: serde_json::Value,
    ) {
        let res = repos::security_events::insert(
            &self.db,
            &NewSecurityEvent {
                kind,
                user_id,
                ip: actor.ip.as_deref(),
                user_agent: actor.user_agent.as_deref(),
                details,
            },
        )
        .await;
        if let Err(e) = res {
            tracing::error!(error = %e, kind = kind.as_str(), "failed to record security event");
        }
        tracing::info!(kind = kind.as_str(), user_id = ?user_id, "security event");
    }

    async fn profile_or_internal(&self, user_id: Uuid) -> AppResult<UserProfile> {
        self.load_profile(user_id)
            .await?
            .ok_or(AppError::NotFound("user"))
    }

    pub async fn register(&self, actor: &Actor, input: RegisterInput) -> AppResult<AuthSession> {
        self.rate_limiter.hit(
            &format!("register:{}", ip_key(actor)),
            policy::REGISTER_PER_IP,
        )?;
        let email = normalize_email(&input.email);
        let username = input.username.trim().to_string();
        let display_name = input
            .display_name
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| username.clone());
        domain::error::Validator::new()
            .add(validate_email(&email))
            .add(validate_username(&username))
            .add(validate_len("displayName", &display_name, 1, 64))
            .add(validate_password(&input.password))
            .finish()?;

        let hash = crypto::hash_password(&input.password).map_err(AppError::internal)?;
        let user_id = domain::new_id();
        let mut tx = self.db.begin().await?;
        let inserted = repos::users::insert(
            &mut *tx,
            &NewUser {
                id: user_id,
                email: &email,
                username: &username,
                display_name: &display_name,
                password_hash: &hash,
            },
        )
        .await;
        if let Err(e) = &inserted {
            if infrastructure::db::is_unique_violation(e) {
                let field = if infrastructure::db::constraint_name(e).as_deref()
                    == Some("idx_users_email")
                {
                    "email"
                } else {
                    "username"
                };
                return Err(AppError::Conflict(format!("{field} already in use")));
            }
        }
        inserted?;
        let role = repos::roles::find_by_key(&mut *tx, DEFAULT_ROLE)
            .await?
            .ok_or_else(|| AppError::internal("default role missing"))?;
        repos::roles::assign(&mut *tx, user_id, role.id, None).await?;
        tx.commit().await?;

        self.security_event(
            SecurityEventKind::Registered,
            Some(user_id),
            actor,
            serde_json::json!({}),
        )
        .await;
        self.notice_device(actor, user_id, input.device.as_deref(), false)
            .await;
        let tokens = self.open_session(actor, user_id).await?;
        Ok(AuthSession {
            tokens,
            profile: self.profile_or_internal(user_id).await?,
        })
    }

    /// Authenticates by e-mail or username. The error never reveals whether the
    /// account exists.
    pub async fn login(&self, actor: &Actor, input: Credentials) -> AppResult<AuthSession> {
        let login = input.login.trim();
        let password = input.password.as_str();
        if login.is_empty() || password.is_empty() || password.len() > 1024 {
            return Err(AppError::validation("login", "invalid credentials"));
        }
        let account_key = format!("login:acct:{}", login.to_lowercase());
        for (key, limit) in [
            (format!("login:ip:{}", ip_key(actor)), policy::LOGIN_PER_IP),
            (account_key.clone(), policy::LOGIN_PER_ACCOUNT),
        ] {
            if let Err(e) = self.rate_limiter.hit(&key, limit) {
                self.security_event(
                    SecurityEventKind::RateLimited,
                    None,
                    actor,
                    serde_json::json!({ "operation": "login" }),
                )
                .await;
                return Err(e);
            }
        }

        let user = repos::users::find_by_login(&self.db, login).await?;
        let hash = user
            .as_ref()
            .map(|u| u.password_hash.as_str())
            .unwrap_or(crypto::dummy_hash());
        let password_ok = crypto::verify_password(password, hash);
        let user = match user {
            Some(u) if password_ok => u,
            other => {
                self.security_event(
                    SecurityEventKind::LoginFailed,
                    other.map(|u| u.id),
                    actor,
                    serde_json::json!({ "reason": "bad_credentials" }),
                )
                .await;
                return Err(AppError::validation("login", "invalid credentials"));
            }
        };
        if !user.status.can_sign_in() {
            self.security_event(
                SecurityEventKind::LoginBlocked,
                Some(user.id),
                actor,
                serde_json::json!({ "status": user.status.as_str() }),
            )
            .await;
            return Err(AppError::Forbidden);
        }
        self.check_second_step(actor, user.id, input.code.as_deref())
            .await?;
        self.rate_limiter.reset(&account_key);
        repos::users::touch_login(&self.db, user.id).await?;
        self.notice_device(actor, user.id, input.device.as_deref(), true)
            .await;
        let tokens = self.open_session(actor, user.id).await?;
        self.security_event(
            SecurityEventKind::LoginSucceeded,
            Some(user.id),
            actor,
            serde_json::json!({}),
        )
        .await;
        Ok(AuthSession {
            tokens,
            profile: self.profile_or_internal(user.id).await?,
        })
    }

    /// Exchanges a refresh token for a new token pair (rotation: the old
    /// refresh token stops working). Presenting an already rotated token
    /// again revokes the session it belonged to (see `REFRESH_REUSE_GRACE`).
    pub async fn refresh(&self, actor: &Actor, refresh_token: &str) -> AppResult<AuthSession> {
        self.rate_limiter.hit(
            &format!("refresh:{}", ip_key(actor)),
            policy::REFRESH_PER_IP,
        )?;
        let (tokens, access_hash, refresh_hash) = self.new_tokens();
        let rotated = repos::sessions::rotate(
            &self.db,
            &crypto::token_hash(refresh_token),
            &access_hash,
            &refresh_hash,
            tokens.access_expires_at,
            tokens.refresh_expires_at,
        )
        .await?;
        let Some((_session, user_id)) = rotated else {
            self.check_refresh_reuse(actor, refresh_token).await;
            return Err(AppError::Unauthenticated);
        };
        self.security_event(
            SecurityEventKind::SessionRefreshed,
            Some(user_id),
            actor,
            serde_json::json!({}),
        )
        .await;
        Ok(AuthSession {
            tokens,
            profile: self.profile_or_internal(user_id).await?,
        })
    }

    /// Called when a refresh token did not match a live session: if it is a
    /// token the session already rotated away from, someone else holds a copy.
    async fn check_refresh_reuse(&self, actor: &Actor, refresh_token: &str) {
        let retired =
            match repos::sessions::find_retired(&self.db, &crypto::token_hash(refresh_token)).await
            {
                Ok(Some(r)) => r,
                Ok(None) => return,
                Err(e) => {
                    tracing::error!(error = %e, "refresh reuse lookup failed");
                    return;
                }
            };
        if retired.session_revoked || Utc::now() - retired.retired_at < REFRESH_REUSE_GRACE {
            return;
        }
        let result: AppResult<bool> = async {
            let mut tx = self.db.begin().await?;
            let revoked =
                repos::sessions::revoke(&mut *tx, retired.session_id, retired.user_id).await?;
            if revoked {
                // the request is anonymous: the audit entry names the affected
                // account as its subject
                audit::record(
                    &mut *tx,
                    actor,
                    "session.refresh_reused",
                    "user",
                    Some(retired.user_id),
                    serde_json::json!({ "sessionId": retired.session_id }),
                )
                .await?;
            }
            tx.commit().await?;
            Ok(revoked)
        }
        .await;
        match result {
            Ok(true) => {
                self.security_event(
                    SecurityEventKind::RefreshTokenReused,
                    Some(retired.user_id),
                    actor,
                    serde_json::json!({ "sessionId": retired.session_id }),
                )
                .await;
            }
            Ok(false) => {}
            Err(e) => tracing::error!(error = ?e, "failed to revoke a session after refresh reuse"),
        }
    }

    /// Resolves an access token into an authenticated actor.
    pub async fn authenticate(
        &self,
        mut actor: Actor,
        access_token: &str,
    ) -> Result<Actor, TokenProblem> {
        if !access_token.starts_with(ACCESS_PREFIX) || access_token.len() > 128 {
            return Err(TokenProblem::Invalid);
        }
        let found =
            repos::sessions::find_by_access_hash(&self.db, &crypto::token_hash(access_token))
                .await
                .map_err(|e| {
                    tracing::error!(error = %e, "session lookup failed");
                    TokenProblem::Invalid
                })?;
        let Some(auth) = found else {
            return Err(TokenProblem::Invalid);
        };
        let now = Utc::now();
        if auth.access_expires_at <= now {
            return Err(TokenProblem::Expired);
        }
        if now - auth.last_used_at > chrono::Duration::minutes(5) {
            if let Err(e) = repos::sessions::touch(&self.db, auth.session_id).await {
                tracing::warn!(error = %e, "failed to update session activity");
            }
        }
        if auth.in_groups {
            match repos::groups::seats(&self.db, auth.user_id).await {
                Ok(seats) => actor.groups = seats,
                // without them the person can only read
                Err(e) => tracing::error!(error = %e, "groups of a user could not be read"),
            }
        }
        actor.permissions = auth.permission_set();
        actor.user_id = Some(auth.user_id);
        actor.session_id = Some(auth.session_id);
        Ok(actor)
    }

    pub async fn logout(&self, actor: &Actor) -> AppResult<bool> {
        let user = actor.require_user()?;
        let Some(session) = actor.session_id else {
            return Ok(false);
        };
        let revoked = repos::sessions::revoke(&self.db, session, user).await?;
        self.security_event(
            SecurityEventKind::Logout,
            Some(user),
            actor,
            serde_json::json!({}),
        )
        .await;
        Ok(revoked)
    }

    /// Ends every session of the current user (including this one).
    pub async fn logout_all(&self, actor: &Actor) -> AppResult<u64> {
        let user = actor.require_user()?;
        let n = repos::sessions::revoke_all(&self.db, user, None).await?;
        self.security_event(
            SecurityEventKind::SessionRevoked,
            Some(user),
            actor,
            serde_json::json!({ "count": n }),
        )
        .await;
        Ok(n)
    }

    pub async fn my_sessions(&self, actor: &Actor) -> AppResult<Vec<domain::identity::Session>> {
        let user = actor.require_user()?;
        Ok(repos::sessions::list_active(&self.db, user).await?)
    }

    pub async fn revoke_my_session(&self, actor: &Actor, session_id: Uuid) -> AppResult<bool> {
        let user = actor.require_user()?;
        let ok = repos::sessions::revoke(&self.db, session_id, user).await?;
        if !ok {
            return Err(AppError::NotFound("session"));
        }
        self.security_event(
            SecurityEventKind::SessionRevoked,
            Some(user),
            actor,
            serde_json::json!({ "sessionId": session_id }),
        )
        .await;
        Ok(true)
    }

    /// Always succeeds (does not reveal whether the e-mail exists).
    pub async fn request_password_reset(&self, actor: &Actor, email: &str) -> AppResult<()> {
        self.rate_limiter.hit(
            &format!("reset:ip:{}", ip_key(actor)),
            policy::RESET_REQUEST_PER_IP,
        )?;
        let email = normalize_email(email);
        validate_email(&email)?;
        if self
            .rate_limiter
            .hit(
                &format!("reset:acct:{email}"),
                policy::RESET_REQUEST_PER_ACCOUNT,
            )
            .is_err()
        {
            // Silently drop to avoid mail bombing while not revealing anything.
            return Ok(());
        }
        let Some(user) = repos::users::find_by_email(&self.db, &email).await? else {
            return Ok(());
        };
        if !user.status.can_sign_in() {
            return Ok(());
        }
        let token = crypto::generate_token(RESET_PREFIX);
        let mut tx = self.db.begin().await?;
        repos::password_resets::invalidate_for_user(&mut *tx, user.id).await?;
        repos::password_resets::insert(
            &mut *tx,
            user.id,
            &crypto::token_hash(&token),
            Utc::now() + self.settings.password_reset_ttl,
        )
        .await?;
        tx.commit().await?;

        let link = format!(
            "{}/reset-password?token={}",
            self.settings.reader_public_url.trim_end_matches('/'),
            token
        );
        let minutes = self.settings.password_reset_ttl.as_secs() / 60;
        let email_msg = Email::new(
            user.email.clone(),
            "Redefinição de senha",
            format!(
                "Olá, {}!\n\nRecebemos um pedido para redefinir sua senha. Use o link abaixo \
                 (válido por {minutes} minutos e apenas uma vez):\n\n{link}\n\n\
                 Se você não fez este pedido, ignore esta mensagem.",
                user.display_name
            ),
        );
        if let Err(e) = self.mailer.send(email_msg).await {
            tracing::error!(error = %e, "failed to send password reset e-mail");
        }
        self.security_event(
            SecurityEventKind::PasswordResetRequested,
            Some(user.id),
            actor,
            serde_json::json!({}),
        )
        .await;
        Ok(())
    }

    /// Consumes a single-use reset token, sets the new password and revokes
    /// every session of the account.
    pub async fn reset_password(
        &self,
        actor: &Actor,
        token: &str,
        new_password: &str,
    ) -> AppResult<()> {
        self.rate_limiter.hit(
            &format!("reset-confirm:{}", ip_key(actor)),
            policy::RESET_CONFIRM_PER_IP,
        )?;
        validate_password(new_password)?;
        let hash = crypto::hash_password(new_password).map_err(AppError::internal)?;
        let mut tx = self.db.begin().await?;
        let Some(user_id) =
            repos::password_resets::consume(&mut *tx, &crypto::token_hash(token)).await?
        else {
            return Err(AppError::validation("token", "invalid or expired token"));
        };
        repos::users::update_password(&mut *tx, user_id, &hash).await?;
        repos::sessions::revoke_all(&mut *tx, user_id, None).await?;
        tx.commit().await?;
        self.security_event(
            SecurityEventKind::PasswordResetCompleted,
            Some(user_id),
            actor,
            serde_json::json!({}),
        )
        .await;
        Ok(())
    }

    /// Changes the password and ends every *other* session.
    pub async fn change_password(
        &self,
        actor: &Actor,
        current: &str,
        new_password: &str,
    ) -> AppResult<()> {
        let user_id = actor.require_user()?;
        self.rate_limiter.hit(
            &format!("pwchange:{user_id}"),
            policy::PASSWORD_CHANGE_PER_USER,
        )?;
        let user = repos::users::find_by_id(&self.db, user_id)
            .await?
            .ok_or(AppError::Unauthenticated)?;
        if !crypto::verify_password(current, &user.password_hash) {
            return Err(AppError::validation(
                "currentPassword",
                "incorrect password",
            ));
        }
        validate_password(new_password)?;
        let hash = crypto::hash_password(new_password).map_err(AppError::internal)?;
        let mut tx = self.db.begin().await?;
        repos::users::update_password(&mut *tx, user_id, &hash).await?;
        repos::sessions::revoke_all(&mut *tx, user_id, actor.session_id).await?;
        tx.commit().await?;
        self.security_event(
            SecurityEventKind::PasswordChanged,
            Some(user_id),
            actor,
            serde_json::json!({}),
        )
        .await;
        Ok(())
    }
}
