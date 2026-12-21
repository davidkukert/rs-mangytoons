use domain::{identity::User, Permission};
use sqlx::PgExecutor;
use uuid::Uuid;

pub const USER_COLUMNS: &str = "u.id, u.email, u.username, u.display_name, u.password_hash, \
    u.status, u.preferences, u.last_login_at, u.created_at, u.updated_at, u.deleted_at";

pub async fn find_by_id<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS} FROM users u WHERE u.id = $1 AND u.deleted_at IS NULL"
    ))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Role keys of a user.
pub async fn role_keys<'e>(db: impl PgExecutor<'e>, user_id: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT r.key FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = $1 ORDER BY r.key",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// Effective permissions of a user (union of all roles).
pub async fn permissions<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
) -> sqlx::Result<Vec<Permission>> {
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT rp.permission_key FROM user_roles ur \
         JOIN role_permissions rp ON rp.role_id = ur.role_id WHERE ur.user_id = $1",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(keys.iter().filter_map(|k| k.parse().ok()).collect())
}
