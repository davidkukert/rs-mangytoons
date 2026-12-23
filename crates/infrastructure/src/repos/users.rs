use domain::{identity::User, Permission};
use sqlx::AssertSqlSafe;
use sqlx::PgExecutor;
use uuid::Uuid;

pub const USER_COLUMNS: &str = "u.id, u.email, u.username, u.display_name, u.password_hash, \
    u.status, u.preferences, u.last_login_at, u.created_at, u.updated_at, u.deleted_at";

pub async fn find_by_id<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(AssertSqlSafe(format!(
        "SELECT {USER_COLUMNS} FROM users u WHERE u.id = $1 AND u.deleted_at IS NULL"
    )))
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

pub struct NewUser<'a> {
    pub id: Uuid,
    pub email: &'a str,
    pub username: &'a str,
    pub display_name: &'a str,
    pub password_hash: &'a str,
}

pub async fn insert<'e>(db: impl PgExecutor<'e>, u: &NewUser<'_>) -> sqlx::Result<User> {
    sqlx::query_as::<_, User>(AssertSqlSafe(format!(
        "INSERT INTO users AS u (id, email, username, display_name, password_hash) \
         VALUES ($1, $2, $3, $4, $5) RETURNING {USER_COLUMNS}"
    )))
    .bind(u.id)
    .bind(u.email)
    .bind(u.username)
    .bind(u.display_name)
    .bind(u.password_hash)
    .fetch_one(db)
    .await
}

/// Finds a live user by e-mail or username (case-insensitive).
pub async fn find_by_login<'e>(db: impl PgExecutor<'e>, login: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(AssertSqlSafe(format!(
        "SELECT {USER_COLUMNS} FROM users u WHERE u.deleted_at IS NULL \
         AND (lower(u.email) = lower($1) OR lower(u.username) = lower($1)) LIMIT 1"
    )))
    .bind(login)
    .fetch_optional(db)
    .await
}

pub async fn find_by_email<'e>(db: impl PgExecutor<'e>, email: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(AssertSqlSafe(format!(
        "SELECT {USER_COLUMNS} FROM users u WHERE u.deleted_at IS NULL AND lower(u.email) = lower($1)"
    )))
    .bind(email)
    .fetch_optional(db)
    .await
}

pub async fn find_many<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<Vec<User>> {
    sqlx::query_as::<_, User>(AssertSqlSafe(format!(
        "SELECT {USER_COLUMNS} FROM users u WHERE u.id = ANY($1)"
    )))
    .bind(ids)
    .fetch_all(db)
    .await
}

pub async fn update_password<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    hash: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(hash)
        .execute(db)
        .await
        .map(|_| ())
}

pub async fn touch_login<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET last_login_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

pub async fn update_profile<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    display_name: Option<&str>,
    preferences: Option<&serde_json::Value>,
) -> sqlx::Result<User> {
    sqlx::query_as::<_, User>(AssertSqlSafe(format!(
        "UPDATE users u SET display_name = COALESCE($2, u.display_name), \
         preferences = COALESCE($3, u.preferences), updated_at = now() \
         WHERE u.id = $1 RETURNING {USER_COLUMNS}"
    )))
    .bind(id)
    .bind(display_name)
    .bind(preferences)
    .fetch_one(db)
    .await
}

pub async fn set_status<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    status: domain::identity::UserStatus,
) -> sqlx::Result<User> {
    sqlx::query_as::<_, User>(AssertSqlSafe(format!(
        "UPDATE users u SET status = $2, updated_at = now() WHERE u.id = $1 RETURNING {USER_COLUMNS}"
    )))
    .bind(id)
    .bind(status)
    .fetch_one(db)
    .await
}

#[derive(Debug, Clone, Default)]
pub struct UserQuery {
    pub search: Option<String>,
    pub status: Option<domain::identity::UserStatus>,
    pub role_key: Option<String>,
    /// Keyset cursor on (created_at DESC, id DESC).
    pub after: Option<(chrono::DateTime<chrono::Utc>, Uuid)>,
    pub limit: i64,
}

fn push_user_filters(qb: &mut sqlx::QueryBuilder<sqlx::Postgres>, q: &UserQuery) {
    qb.push(" WHERE u.deleted_at IS NULL");
    if let Some(search) = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!(
            "%{}%",
            search
                .to_lowercase()
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        qb.push(" AND (lower(u.email) LIKE ")
            .push_bind(pattern.clone())
            .push(" OR lower(u.username) LIKE ")
            .push_bind(pattern.clone())
            .push(" OR lower(u.display_name) LIKE ")
            .push_bind(pattern)
            .push(")");
    }
    if let Some(status) = q.status {
        qb.push(" AND u.status = ").push_bind(status);
    }
    if let Some(role) = &q.role_key {
        qb.push(" AND EXISTS (SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id WHERE ur.user_id = u.id AND r.key = ")
            .push_bind(role.clone())
            .push(")");
    }
}

pub async fn search<'e>(db: impl PgExecutor<'e>, q: &UserQuery) -> sqlx::Result<Vec<User>> {
    let mut qb = sqlx::QueryBuilder::new(format!("SELECT {USER_COLUMNS} FROM users u"));
    push_user_filters(&mut qb, q);
    if let Some((at, id)) = q.after {
        qb.push(" AND (u.created_at, u.id) < (")
            .push_bind(at)
            .push(", ")
            .push_bind(id)
            .push(")");
    }
    qb.push(" ORDER BY u.created_at DESC, u.id DESC LIMIT ")
        .push_bind(q.limit);
    qb.build_query_as::<User>().fetch_all(db).await
}

pub async fn count<'e>(db: impl PgExecutor<'e>, q: &UserQuery) -> sqlx::Result<i64> {
    let mut qb = sqlx::QueryBuilder::new("SELECT count(*) FROM users u");
    push_user_filters(&mut qb, q);
    qb.build_query_scalar::<i64>().fetch_one(db).await
}

/// Role keys per user (batch).
pub async fn role_keys_for<'e>(
    db: impl PgExecutor<'e>,
    user_ids: &[Uuid],
) -> sqlx::Result<std::collections::HashMap<Uuid, Vec<String>>> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT ur.user_id, r.key FROM user_roles ur JOIN roles r ON r.id = ur.role_id \
         WHERE ur.user_id = ANY($1) ORDER BY r.key",
    )
    .bind(user_ids)
    .fetch_all(db)
    .await?;
    let mut out: std::collections::HashMap<Uuid, Vec<String>> = Default::default();
    for (u, k) in rows {
        out.entry(u).or_default().push(k);
    }
    Ok(out)
}

pub async fn set_recommendations<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    enabled: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE users SET preferences = preferences || jsonb_build_object('recommendations', $2::boolean) WHERE id = $1",
    )
    .bind(user)
    .bind(enabled)
    .execute(db)
    .await
    .map(|_| ())
}
