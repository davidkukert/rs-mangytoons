use domain::identity::Role;
use sqlx::AssertSqlSafe;
use sqlx::PgExecutor;
use uuid::Uuid;

const ROLE_COLUMNS: &str =
    "r.id, r.key, r.name, r.description, r.is_system, r.created_at, r.updated_at";

pub async fn list<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<Role>> {
    sqlx::query_as::<_, Role>(AssertSqlSafe(format!(
        "SELECT {ROLE_COLUMNS} FROM roles r ORDER BY r.is_system DESC, r.name"
    )))
    .fetch_all(db)
    .await
}

pub async fn find_by_key<'e>(db: impl PgExecutor<'e>, key: &str) -> sqlx::Result<Option<Role>> {
    sqlx::query_as::<_, Role>(AssertSqlSafe(format!(
        "SELECT {ROLE_COLUMNS} FROM roles r WHERE r.key = $1"
    )))
    .bind(key)
    .fetch_optional(db)
    .await
}

pub async fn find_by_id<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Role>> {
    sqlx::query_as::<_, Role>(AssertSqlSafe(format!(
        "SELECT {ROLE_COLUMNS} FROM roles r WHERE r.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn insert<'e>(
    db: impl PgExecutor<'e>,
    key: &str,
    name: &str,
    description: &str,
) -> sqlx::Result<Role> {
    sqlx::query_as::<_, Role>(AssertSqlSafe(format!(
        "INSERT INTO roles AS r (id, key, name, description) VALUES ($1, $2, $3, $4) RETURNING {ROLE_COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(key)
    .bind(name)
    .bind(description)
    .fetch_one(db)
    .await
}

pub async fn update<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    name: &str,
    description: &str,
) -> sqlx::Result<Role> {
    sqlx::query_as::<_, Role>(AssertSqlSafe(format!(
        "UPDATE roles r SET name = $2, description = $3, updated_at = now() WHERE r.id = $1 RETURNING {ROLE_COLUMNS}"
    )))
    .bind(id)
    .bind(name)
    .bind(description)
    .fetch_one(db)
    .await
}

pub async fn delete<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM roles WHERE id = $1 AND NOT is_system")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

pub async fn permissions_of<'e>(
    db: impl PgExecutor<'e>,
    role_id: Uuid,
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT permission_key FROM role_permissions WHERE role_id = $1 ORDER BY permission_key",
    )
    .bind(role_id)
    .fetch_all(db)
    .await
}

pub async fn set_permissions(
    tx: &mut sqlx::PgConnection,
    role_id: Uuid,
    keys: &[String],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM role_permissions WHERE role_id = $1")
        .bind(role_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO role_permissions (role_id, permission_key) SELECT $1, unnest($2::text[])",
    )
    .bind(role_id)
    .bind(keys)
    .execute(&mut *tx)
    .await
    .map(|_| ())
}

/// All permission keys with descriptions.
pub async fn all_permissions<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<(String, String)>> {
    sqlx::query_as("SELECT key, description FROM permissions ORDER BY key")
        .fetch_all(db)
        .await
}

pub async fn assign<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    role_id: Uuid,
    by: Option<Uuid>,
) -> sqlx::Result<bool> {
    sqlx::query("INSERT INTO user_roles (user_id, role_id, granted_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .bind(role_id)
        .bind(by)
        .execute(db)
        .await
        .map(|r| r.rows_affected() > 0)
}

pub async fn unassign<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    role_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query("DELETE FROM user_roles WHERE user_id = $1 AND role_id = $2")
        .bind(user_id)
        .bind(role_id)
        .execute(db)
        .await
        .map(|r| r.rows_affected() > 0)
}

/// Number of active users holding the role.
pub async fn active_member_count<'e>(db: impl PgExecutor<'e>, role_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM user_roles ur JOIN users u ON u.id = ur.user_id \
         WHERE ur.role_id = $1 AND u.status = 'active' AND u.deleted_at IS NULL",
    )
    .bind(role_id)
    .fetch_one(db)
    .await
}
