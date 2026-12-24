//! Chapters that will come out, for works that show it to readers.

use domain::Timestamp;
use sqlx::{AssertSqlSafe, PgExecutor};
use uuid::Uuid;

use super::library::VISIBLE_WORK;

/// Without the title, which could tell what happens.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Release {
    pub work_id: Uuid,
    pub number: f64,
    pub scheduled_at: Timestamp,
    /// When everyone can read it, if subscribers read it first.
    pub free_at: Option<Timestamp>,
    /// It will be paid, with or without a date to be free.
    pub paid: bool,
}

fn select() -> String {
    format!(
        "c.work_id, c.number, c.scheduled_at, \
           CASE WHEN c.published_at IS NULL AND (SELECT sales_enabled FROM billing_settings) \
             THEN c.scheduled_at + make_interval(days => e.days) END AS free_at, \
           (c.published_at IS NULL AND e.work_id IS NOT NULL AND (SELECT sales_enabled FROM billing_settings)) AS paid \
         FROM chapters c JOIN works w ON w.id = c.work_id LEFT JOIN early_access e ON e.work_id = w.id \
         WHERE {VISIBLE_WORK} AND w.show_schedule AND c.deleted_at IS NULL \
           AND c.publication_status = 'draft' AND c.scheduled_at > now()"
    )
}

/// Until the end of the day in Brasília, `days` days counting today.
pub async fn upcoming<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
    limit: i64,
) -> sqlx::Result<Vec<Release>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {} AND c.scheduled_at < ((now() AT TIME ZONE 'America/Sao_Paulo')::date + $1)::timestamp \
           AT TIME ZONE 'America/Sao_Paulo' ORDER BY c.scheduled_at, w.title, c.position LIMIT $2",
        select()
    )))
    .bind(days)
    .bind(limit)
    .fetch_all(db)
    .await
}

/// The next one of each work.
pub async fn next<'e>(db: impl PgExecutor<'e>, works: &[Uuid]) -> sqlx::Result<Vec<Release>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT DISTINCT ON (c.work_id) {} AND c.work_id = ANY($1) \
         ORDER BY c.work_id, c.scheduled_at, c.position",
        select()
    )))
    .bind(works)
    .fetch_all(db)
    .await
}
