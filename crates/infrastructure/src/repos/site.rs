//! Choices that hold for the whole site.

use sqlx::{PgConnection, PgExecutor};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SiteSettings {
    pub adult_works: bool,
    pub two_factor_for_staff: bool,
    /// Published works that nobody sees while adult works are off.
    pub off_air: i64,
    /// Accounts with access to the panel and without the second step.
    pub staff_without_two_factor: i64,
    /// Older Android apps have to be updated.
    pub app_min_version: Option<String>,
}

pub async fn settings<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<SiteSettings> {
    sqlx::query_as(
        "SELECT adult_works, two_factor_for_staff, app_min_version, (SELECT count(*) FROM works \
           WHERE off_air AND deleted_at IS NULL AND publication_status = 'published') AS off_air, \
           (SELECT count(*) FROM users u WHERE u.deleted_at IS NULL AND u.status = 'active' \
             AND EXISTS (SELECT 1 FROM user_roles ur JOIN role_permissions rp ON rp.role_id = ur.role_id WHERE ur.user_id = u.id) \
             AND NOT EXISTS (SELECT 1 FROM two_factor t WHERE t.user_id = u.id AND t.enabled_at IS NOT NULL)) \
             AS staff_without_two_factor \
         FROM site_settings",
    )
    .fetch_one(db)
    .await
}

/// Puts the published works for adults on or off the air. False when it was
/// already so.
pub async fn set_adult_works(conn: &mut PgConnection, enabled: bool) -> sqlx::Result<bool> {
    let changed = sqlx::query("UPDATE site_settings SET adult_works = $1 WHERE adult_works <> $1")
        .bind(enabled)
        .execute(&mut *conn)
        .await?
        .rows_affected()
        == 1;
    if changed {
        // the trigger decides the value
        sqlx::query("UPDATE works SET off_air = off_air WHERE content_rating = 'mature'")
            .execute(conn)
            .await?;
    }
    Ok(changed)
}

/// False when it was already so.
pub async fn set_two_factor_for_staff<'e>(
    db: impl PgExecutor<'e>,
    enabled: bool,
) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE site_settings SET two_factor_for_staff = $1 WHERE two_factor_for_staff <> $1",
    )
    .bind(enabled)
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
}

pub async fn app_min_version<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT app_min_version FROM site_settings")
        .fetch_one(db)
        .await
}

/// False when it was already so.
pub async fn set_app_min_version<'e>(
    db: impl PgExecutor<'e>,
    version: Option<&str>,
) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE site_settings SET app_min_version = $1 WHERE app_min_version IS DISTINCT FROM $1",
    )
    .bind(version)
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
}
