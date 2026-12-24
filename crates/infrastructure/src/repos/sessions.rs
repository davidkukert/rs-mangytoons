use chrono::{DateTime, Utc};
use domain::{identity::Session, Permission};
use sqlx::AssertSqlSafe;
use sqlx::PgExecutor;
use uuid::Uuid;

const SESSION_COLUMNS: &str = "s.id, s.user_id, s.access_expires_at, s.refresh_expires_at, \
    s.user_agent, s.ip, s.created_at, s.last_used_at, s.revoked_at";

pub struct NewSession<'a> {
    pub id: Uuid,
    pub user_id: Uuid,
    pub access_hash: &'a [u8],
    pub refresh_hash: &'a [u8],
    pub access_expires_at: DateTime<Utc>,
    pub refresh_expires_at: DateTime<Utc>,
    pub user_agent: Option<&'a str>,
    pub ip: Option<&'a str>,
}

pub async fn insert<'e>(db: impl PgExecutor<'e>, s: &NewSession<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO sessions (id, user_id, access_token_hash, refresh_token_hash, \
         access_expires_at, refresh_expires_at, user_agent, ip) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(s.id)
    .bind(s.user_id)
    .bind(s.access_hash)
    .bind(s.refresh_hash)
    .bind(s.access_expires_at)
    .bind(s.refresh_expires_at)
    .bind(s.user_agent)
    .bind(s.ip)
    .execute(db)
    .await
    .map(|_| ())
}

/// Result of resolving an access token.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Authenticated {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub access_expires_at: DateTime<Utc>,
    pub last_used_at: DateTime<Utc>,
    pub permissions: Vec<String>,
    /// Works in some group: which ones is asked apart.
    pub in_groups: bool,
}

impl Authenticated {
    pub fn permission_set(&self) -> std::collections::HashSet<Permission> {
        self.permissions
            .iter()
            .filter_map(|p| p.parse().ok())
            .collect()
    }
}

/// Resolves a (hashed) access token of an active, live user. Expired tokens
/// are returned too so the caller can distinguish "expired" from "invalid".
pub async fn find_by_access_hash<'e>(
    db: impl PgExecutor<'e>,
    hash: &[u8],
) -> sqlx::Result<Option<Authenticated>> {
    sqlx::query_as::<_, Authenticated>(
        "SELECT s.id AS session_id, s.user_id, s.access_expires_at, s.last_used_at, \
           COALESCE((SELECT array_agg(DISTINCT rp.permission_key) FROM user_roles ur \
             JOIN role_permissions rp ON rp.role_id = ur.role_id WHERE ur.user_id = s.user_id \
               AND (NOT (SELECT two_factor_for_staff FROM site_settings) OR EXISTS (SELECT 1 FROM two_factor t \
                 WHERE t.user_id = s.user_id AND t.enabled_at IS NOT NULL))), '{}') AS permissions, \
           EXISTS (SELECT 1 FROM group_members gm WHERE gm.user_id = s.user_id AND gm.joined_at IS NOT NULL) AS in_groups \
         FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.access_token_hash = $1 AND s.revoked_at IS NULL \
           AND u.status = 'active' AND u.deleted_at IS NULL",
    )
    .bind(hash)
    .fetch_optional(db)
    .await
}

pub async fn touch<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE sessions SET last_used_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

/// Atomically rotates both tokens of a live session identified by its
/// refresh token. Returns `(session_id, user_id)` on success.
/// Swaps the token pair of the session that owns `old_refresh_hash` and
/// remembers the old refresh token (reuse detection, see `find_retired`).
/// Retired tokens of that session that are past their expiry are pruned.
pub async fn rotate<'e>(
    db: impl PgExecutor<'e>,
    old_refresh_hash: &[u8],
    new_access_hash: &[u8],
    new_refresh_hash: &[u8],
    access_expires_at: DateTime<Utc>,
    refresh_expires_at: DateTime<Utc>,
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    sqlx::query_as::<_, (Uuid, Uuid)>(
        "WITH old AS ( \
           SELECT s.id, s.refresh_expires_at FROM sessions s JOIN users u ON u.id = s.user_id \
           WHERE s.refresh_token_hash = $1 AND s.revoked_at IS NULL AND s.refresh_expires_at > now() \
             AND u.status = 'active' AND u.deleted_at IS NULL \
           FOR UPDATE OF s), \
         rotated AS ( \
           UPDATE sessions s SET access_token_hash = $2, refresh_token_hash = $3, \
             access_expires_at = $4, refresh_expires_at = $5, last_used_at = now() \
           FROM old WHERE s.id = old.id RETURNING s.id, s.user_id), \
         retired AS ( \
           INSERT INTO session_refresh_history (token_hash, session_id, expires_at) \
           SELECT $1, old.id, old.refresh_expires_at FROM old), \
         pruned AS ( \
           DELETE FROM session_refresh_history h USING old \
           WHERE h.session_id = old.id AND h.expires_at <= now()) \
         SELECT id, user_id FROM rotated",
    )
    .bind(old_refresh_hash)
    .bind(new_access_hash)
    .bind(new_refresh_hash)
    .bind(access_expires_at)
    .bind(refresh_expires_at)
    .fetch_optional(db)
    .await
}

/// A refresh token that was already rotated away from.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RetiredRefresh {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub retired_at: DateTime<Utc>,
    pub session_revoked: bool,
}

/// Looks up a retired (already rotated) refresh token that has not expired.
pub async fn find_retired<'e>(
    db: impl PgExecutor<'e>,
    refresh_hash: &[u8],
) -> sqlx::Result<Option<RetiredRefresh>> {
    sqlx::query_as::<_, RetiredRefresh>(
        "SELECT h.session_id, s.user_id, h.retired_at, s.revoked_at IS NOT NULL AS session_revoked \
         FROM session_refresh_history h JOIN sessions s ON s.id = h.session_id \
         WHERE h.token_hash = $1 AND h.expires_at > now()",
    )
    .bind(refresh_hash)
    .fetch_optional(db)
    .await
}

pub async fn revoke<'e>(db: impl PgExecutor<'e>, id: Uuid, user_id: Uuid) -> sqlx::Result<bool> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL")
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await
        .map(|r| r.rows_affected() > 0)
}

/// Revokes every live session of a user, optionally keeping one.
pub async fn revoke_all<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    except: Option<Uuid>,
) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL \
         AND ($2::uuid IS NULL OR id <> $2)",
    )
    .bind(user_id)
    .bind(except)
    .execute(db)
    .await
    .map(|r| r.rows_affected())
}

/// Live (not revoked, refresh not expired) sessions of a user.
pub async fn list_active<'e>(db: impl PgExecutor<'e>, user_id: Uuid) -> sqlx::Result<Vec<Session>> {
    sqlx::query_as::<_, Session>(AssertSqlSafe(format!(
        "SELECT {SESSION_COLUMNS} FROM sessions s WHERE s.user_id = $1 AND s.revoked_at IS NULL \
         AND s.refresh_expires_at > now() ORDER BY s.last_used_at DESC LIMIT 100"
    )))
    .bind(user_id)
    .fetch_all(db)
    .await
}
