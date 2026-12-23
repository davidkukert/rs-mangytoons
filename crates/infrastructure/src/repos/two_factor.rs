//! Sign-in in two steps, and the devices each account is known to use.

use domain::Timestamp;
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TwoFactor {
    pub secret: Vec<u8>,
    pub enabled_at: Option<Timestamp>,
    pub codes_left: i64,
}

pub async fn find<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Option<TwoFactor>> {
    sqlx::query_as(
        "SELECT secret, enabled_at, (SELECT count(*) FROM recovery_codes c \
           WHERE c.user_id = t.user_id AND c.used_at IS NULL) AS codes_left \
         FROM two_factor t WHERE user_id = $1",
    )
    .bind(user)
    .fetch_optional(db)
    .await
}

/// Keeps a secret that isn't confirmed yet. False when it is already on.
pub async fn start<'e>(db: impl PgExecutor<'e>, user: Uuid, secret: &[u8]) -> sqlx::Result<bool> {
    sqlx::query(
        "INSERT INTO two_factor (user_id, secret) VALUES ($1, $2) \
         ON CONFLICT (user_id) DO UPDATE SET secret = EXCLUDED.secret, last_step = 0, created_at = now() \
         WHERE two_factor.enabled_at IS NULL",
    )
    .bind(user)
    .bind(secret)
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
}

pub async fn enable<'e>(db: impl PgExecutor<'e>, user: Uuid, step: i64) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE two_factor SET enabled_at = now(), last_step = $2 \
         WHERE user_id = $1 AND enabled_at IS NULL",
    )
    .bind(user)
    .bind(step)
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
}

/// Spends the code of a step. False when it, or a later one, was used.
pub async fn use_step<'e>(db: impl PgExecutor<'e>, user: Uuid, step: i64) -> sqlx::Result<bool> {
    sqlx::query("UPDATE two_factor SET last_step = $2 WHERE user_id = $1 AND last_step < $2")
        .bind(user)
        .bind(step)
        .execute(db)
        .await
        .map(|r| r.rows_affected() == 1)
}

pub async fn use_recovery_code<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    hash: &[u8],
) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE recovery_codes SET used_at = now() \
         WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL",
    )
    .bind(user)
    .bind(hash)
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
}

/// The new codes take the place of all the old ones.
pub async fn replace_recovery_codes(
    conn: &mut PgConnection,
    user: Uuid,
    hashes: &[Vec<u8>],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
        .bind(user)
        .execute(&mut *conn)
        .await?;
    sqlx::query("INSERT INTO recovery_codes (user_id, code_hash) SELECT $1, unnest($2::bytea[])")
        .bind(user)
        .bind(hashes)
        .execute(conn)
        .await
        .map(|_| ())
}

/// Turns it off and forgets the codes. False when it wasn't on.
pub async fn remove(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
        .bind(user)
        .execute(&mut *conn)
        .await?;
    sqlx::query_scalar::<_, bool>(
        "DELETE FROM two_factor WHERE user_id = $1 RETURNING enabled_at IS NOT NULL",
    )
    .bind(user)
    .fetch_optional(conn)
    .await
    .map(|on| on == Some(true))
}

/// The panel asks for the second step and this account, which would have
/// access to it, hasn't turned it on.
pub async fn is_missing<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT (SELECT two_factor_for_staff FROM site_settings) \
           AND EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id \
             WHERE ur.user_id = $1) \
           AND NOT EXISTS (SELECT 1 FROM two_factor WHERE user_id = $1 AND enabled_at IS NOT NULL)",
    )
    .bind(user)
    .fetch_one(db)
    .await
}

/// Remembers a device. True when the account had never used it: accounts from
/// before this list have their old sessions to compare with.
pub async fn remember_device<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    hash: &[u8],
    user_agent: Option<&str>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "WITH known AS (SELECT device_hash FROM known_devices WHERE user_id = $1), \
         kept AS (INSERT INTO known_devices (user_id, device_hash) VALUES ($1, $2) \
           ON CONFLICT (user_id, device_hash) DO UPDATE SET last_seen_at = now()) \
         SELECT NOT EXISTS (SELECT 1 FROM known WHERE device_hash = $2) \
           AND NOT (NOT EXISTS (SELECT 1 FROM known) AND EXISTS (SELECT 1 FROM sessions \
             WHERE user_id = $1 AND user_agent IS NOT DISTINCT FROM $3))",
    )
    .bind(user)
    .bind(hash)
    .bind(user_agent)
    .fetch_one(db)
    .await
}
