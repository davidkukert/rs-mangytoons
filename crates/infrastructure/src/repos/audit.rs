use chrono::{DateTime, Utc};
use domain::audit::AuditLog;
use sqlx::{PgExecutor, Postgres, QueryBuilder};
use uuid::Uuid;

pub struct NewAuditLog<'a> {
    pub actor_id: Option<Uuid>,
    pub action: &'a str,
    pub entity_type: &'a str,
    pub entity_id: Option<Uuid>,
    pub changes: serde_json::Value,
    pub request_id: Option<&'a str>,
}

pub async fn insert<'e>(db: impl PgExecutor<'e>, e: &NewAuditLog<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO audit_logs (id, actor_id, action, entity_type, entity_id, changes, request_id) \
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(Uuid::now_v7())
    .bind(e.actor_id)
    .bind(e.action)
    .bind(e.entity_type)
    .bind(e.entity_id)
    .bind(&e.changes)
    .bind(e.request_id)
    .execute(db)
    .await
    .map(|_| ())
}

#[derive(Debug, Clone, Default)]
pub struct AuditQuery {
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub actor_id: Option<Uuid>,
    pub action: Option<String>,
    pub after: Option<(DateTime<Utc>, Uuid)>,
    pub limit: i64,
}

fn push_filters<'a>(qb: &mut QueryBuilder<'a, Postgres>, q: &'a AuditQuery) {
    qb.push(" WHERE TRUE");
    if let Some(t) = &q.entity_type {
        qb.push(" AND entity_type = ").push_bind(t.clone());
    }
    if let Some(id) = q.entity_id {
        qb.push(" AND entity_id = ").push_bind(id);
    }
    if let Some(id) = q.actor_id {
        qb.push(" AND actor_id = ").push_bind(id);
    }
    if let Some(a) = &q.action {
        qb.push(" AND action = ").push_bind(a.clone());
    }
}

pub async fn search<'e>(db: impl PgExecutor<'e>, q: &AuditQuery) -> sqlx::Result<Vec<AuditLog>> {
    let mut qb = QueryBuilder::new(
        "SELECT id, actor_id, action, entity_type, entity_id, changes, request_id, created_at FROM audit_logs",
    );
    push_filters(&mut qb, q);
    if let Some((at, id)) = q.after {
        qb.push(" AND (created_at, id) < (")
            .push_bind(at)
            .push(", ")
            .push_bind(id)
            .push(")");
    }
    qb.push(" ORDER BY created_at DESC, id DESC LIMIT ")
        .push_bind(q.limit);
    qb.build_query_as::<AuditLog>().fetch_all(db).await
}

pub async fn count<'e>(db: impl PgExecutor<'e>, q: &AuditQuery) -> sqlx::Result<i64> {
    let mut qb = QueryBuilder::new("SELECT count(*) FROM audit_logs");
    push_filters(&mut qb, q);
    qb.build_query_scalar::<i64>().fetch_one(db).await
}
