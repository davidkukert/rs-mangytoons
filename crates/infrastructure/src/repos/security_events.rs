use domain::identity::SecurityEventKind;
use sqlx::PgExecutor;
use uuid::Uuid;

pub struct NewSecurityEvent<'a> {
    pub kind: SecurityEventKind,
    pub user_id: Option<Uuid>,
    pub ip: Option<&'a str>,
    pub user_agent: Option<&'a str>,
    /// Must never contain secrets (passwords, tokens).
    pub details: serde_json::Value,
}

pub async fn insert<'e>(db: impl PgExecutor<'e>, e: &NewSecurityEvent<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO security_events (id, user_id, kind, ip, user_agent, details) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(Uuid::now_v7())
    .bind(e.user_id)
    .bind(e.kind)
    .bind(e.ip)
    .bind(e.user_agent)
    .bind(&e.details)
    .execute(db)
    .await
    .map(|_| ())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SecurityEventRow {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub kind: String,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub details: serde_json::Value,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub async fn list_for_user<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<SecurityEventRow>> {
    sqlx::query_as::<_, SecurityEventRow>(
        "SELECT id, user_id, kind, ip, user_agent, details, created_at FROM security_events \
         WHERE user_id = $1 ORDER BY created_at DESC, id DESC LIMIT $2",
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(db)
    .await
}
