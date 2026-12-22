use std::collections::HashMap;

use domain::{
    report::{Report, ReportKind, ReportStatus},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgExecutor};
use uuid::Uuid;

const COLUMNS: &str = "r.id, r.user_id, r.work_id, r.chapter_id, r.kind, r.page_number, \
    r.details, r.status, r.created_at, r.closed_at";
/// Chapters in the trash need no fixing.
const LIVE: &str = "c.deleted_at IS NULL AND w.deleted_at IS NULL";

pub struct NewReport<'a> {
    pub id: Uuid,
    pub user_id: Uuid,
    pub work_id: Uuid,
    pub chapter_id: Uuid,
    pub kind: ReportKind,
    pub page_number: Option<i32>,
    pub details: &'a str,
}

/// Repeating an open report updates its details instead of adding another.
pub async fn upsert<'e>(db: impl PgExecutor<'e>, r: &NewReport<'_>) -> sqlx::Result<Report> {
    sqlx::query_as::<_, Report>(AssertSqlSafe(format!(
        "INSERT INTO reports AS r (id, user_id, work_id, chapter_id, kind, page_number, details) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (user_id, chapter_id, kind, COALESCE(page_number, 0)) WHERE status = 'open' \
         DO UPDATE SET details = CASE WHEN EXCLUDED.details = '' THEN r.details ELSE EXCLUDED.details END \
         RETURNING {COLUMNS}"
    )))
    .bind(r.id)
    .bind(r.user_id)
    .bind(r.work_id)
    .bind(r.chapter_id)
    .bind(r.kind)
    .bind(r.page_number)
    .bind(r.details)
    .fetch_one(db)
    .await
}

/// A chapter with reports in one state.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReportGroup {
    pub chapter_id: Uuid,
    pub number: f64,
    pub title: String,
    pub work_id: Uuid,
    pub work_title: String,
    pub count: i64,
    pub last_at: Timestamp,
}

/// Most recently reported first; keyset on `(last_at, chapter_id)`.
pub async fn groups<'e>(
    db: impl PgExecutor<'e>,
    status: ReportStatus,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<ReportGroup>> {
    sqlx::query_as::<_, ReportGroup>(AssertSqlSafe(format!(
        "SELECT r.chapter_id, c.number, c.title, w.id AS work_id, w.title AS work_title, \
           count(*) AS count, max(r.created_at) AS last_at \
         FROM reports r JOIN chapters c ON c.id = r.chapter_id JOIN works w ON w.id = r.work_id \
         WHERE r.status = $1 AND {LIVE} GROUP BY r.chapter_id, c.id, w.id \
         HAVING $2::timestamptz IS NULL OR (max(r.created_at), r.chapter_id) < ($2, $3) \
         ORDER BY last_at DESC, r.chapter_id DESC LIMIT $4"
    )))
    .bind(status)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Chapters with reports in this state, and how many reports.
pub async fn totals<'e>(db: impl PgExecutor<'e>, status: ReportStatus) -> sqlx::Result<(i64, i64)> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT count(DISTINCT r.chapter_id), count(*) FROM reports r \
         JOIN chapters c ON c.id = r.chapter_id JOIN works w ON w.id = r.work_id \
         WHERE r.status = $1 AND {LIVE}"
    )))
    .bind(status)
    .fetch_one(db)
    .await
}

/// The most recent reports of each chapter, by page.
pub async fn for_chapters<'e>(
    db: impl PgExecutor<'e>,
    chapters: &[Uuid],
    status: ReportStatus,
    limit: i64,
) -> sqlx::Result<HashMap<Uuid, Vec<Report>>> {
    let rows = sqlx::query_as::<_, Report>(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM (SELECT *, row_number() OVER \
           (PARTITION BY chapter_id ORDER BY created_at DESC, id DESC) AS n \
           FROM reports WHERE chapter_id = ANY($1) AND status = $2) r \
         WHERE r.n <= $3 ORDER BY r.page_number NULLS FIRST, r.created_at DESC, r.id DESC"
    )))
    .bind(chapters)
    .bind(status)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<Report>> = HashMap::new();
    for r in rows {
        out.entry(r.chapter_id).or_default().push(r);
    }
    Ok(out)
}

/// Moves reports to `status`; the ones already there are left alone. Returns
/// what changed.
pub async fn set_status<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
    status: ReportStatus,
    by: Option<Uuid>,
) -> sqlx::Result<Vec<Report>> {
    sqlx::query_as::<_, Report>(AssertSqlSafe(format!(
        "UPDATE reports r SET status = $2, notice_read_at = NULL, \
           closed_at = CASE WHEN $2 = 'open' THEN NULL ELSE now() END, \
           closed_by = CASE WHEN $2 = 'open' THEN NULL ELSE $3::uuid END \
         FROM (SELECT id FROM reports WHERE id = ANY($1) ORDER BY id FOR UPDATE) x \
         WHERE r.id = x.id AND r.status <> $2 RETURNING {COLUMNS}"
    )))
    .bind(ids)
    .bind(status)
    .bind(by)
    .fetch_all(db)
    .await
}
