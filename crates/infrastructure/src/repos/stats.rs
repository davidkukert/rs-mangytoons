//! Sums of reading by day (`reading_days`), and what else changes by day.
//! Days are the ones of Brasília.

use sqlx::{AssertSqlSafe, PgExecutor};
use uuid::Uuid;

use super::library::{VISIBLE_CHAPTER, VISIBLE_WORK};

pub const TODAY: &str = "(now() AT TIME ZONE 'America/Sao_Paulo')::date";

/// Adds to the sums of today.
pub async fn count_reading<'e>(
    db: impl PgExecutor<'e>,
    chapter: Uuid,
    visitor: bool,
    read: bool,
    finished: bool,
) -> sqlx::Result<()> {
    // a visitor only has what is open to all
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO reading_days (chapter_id, day, visitors, work_id, reads, finishes) \
         SELECT c.id, {TODAY}, $2, c.work_id, $3::int, $4::int \
         FROM chapters c JOIN works w ON w.id = c.work_id \
         WHERE c.id = $1 AND (NOT $2 OR ({VISIBLE_WORK} AND {VISIBLE_CHAPTER} \
           AND (NOT (c.held OR coalesce(c.free_at > now(), false)) OR NOT (SELECT sales_enabled FROM billing_settings)))) \
         ON CONFLICT (chapter_id, day, visitors) DO UPDATE SET \
           reads = reading_days.reads + EXCLUDED.reads, \
           finishes = reading_days.finishes + EXCLUDED.finishes"
    )))
    .bind(chapter)
    .bind(visitor)
    .bind(read)
    .bind(finished)
    .execute(db)
    .await
    .map(|_| ())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReadingDay {
    pub day: chrono::NaiveDate,
    pub reads: i64,
    pub finishes: i64,
    /// Part of `reads`.
    pub visitor_reads: i64,
}

/// One row for each of the last `days` days, oldest first: the site, a work
/// or the chapters of a group.
pub async fn days<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
    work: Option<Uuid>,
    group: Option<Uuid>,
) -> sqlx::Result<Vec<ReadingDay>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT d::date AS day, coalesce(sum(r.reads), 0)::bigint AS reads, \
           coalesce(sum(r.finishes), 0)::bigint AS finishes, \
           coalesce(sum(r.reads) FILTER (WHERE r.visitors), 0)::bigint AS visitor_reads \
         FROM generate_series({TODAY} - ($1 - 1), {TODAY}, interval '1 day') d \
         LEFT JOIN reading_days r ON r.day = d::date AND ($2::uuid IS NULL OR r.work_id = $2) \
           AND ($3::uuid IS NULL OR EXISTS (SELECT 1 FROM chapter_groups cg WHERE cg.chapter_id = r.chapter_id AND cg.group_id = $3)) \
         GROUP BY d ORDER BY d"
    )))
    .bind(days)
    .bind(work)
    .bind(group)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WorkReading {
    pub id: Uuid,
    pub title: String,
    pub reads: i64,
    pub finishes: i64,
}

pub async fn works<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
    limit: i64,
) -> sqlx::Result<Vec<WorkReading>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT w.id, w.title, sum(r.reads)::bigint AS reads, sum(r.finishes)::bigint AS finishes \
         FROM reading_days r JOIN works w ON w.id = r.work_id \
         WHERE r.day > {TODAY} - $1 AND w.deleted_at IS NULL \
         GROUP BY w.id ORDER BY reads DESC, w.id LIMIT $2"
    )))
    .bind(days)
    .bind(limit)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChapterReading {
    pub id: Uuid,
    pub work_id: Uuid,
    pub work_title: String,
    pub number: f64,
    pub title: String,
    pub reads: i64,
    pub finishes: i64,
    /// Only for the chapters of one work.
    #[sqlx(default)]
    pub stopped: Option<i64>,
}

/// The most read chapters of the site or of a group, or every one of a work,
/// in order.
pub async fn chapters<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
    work: Option<Uuid>,
    group: Option<Uuid>,
    limit: i64,
) -> sqlx::Result<Vec<ChapterReading>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT c.id, c.work_id, w.title AS work_title, c.number, c.title, \
           coalesce(sum(r.reads), 0)::bigint AS reads, coalesce(sum(r.finishes), 0)::bigint AS finishes \
         FROM chapters c JOIN works w ON w.id = c.work_id \
         LEFT JOIN reading_days r ON r.chapter_id = c.id AND r.day > {TODAY} - $1 \
         WHERE w.deleted_at IS NULL AND c.deleted_at IS NULL \
           AND ((c.work_id = $2 AND c.publication_status = 'published') OR ($2 IS NULL AND r.reads > 0)) \
           AND ($4::uuid IS NULL OR EXISTS (SELECT 1 FROM chapter_groups cg WHERE cg.chapter_id = c.id AND cg.group_id = $4)) \
         GROUP BY c.id, w.id \
         ORDER BY CASE WHEN $2 IS NULL THEN sum(r.reads) END DESC, c.position, c.id LIMIT $3"
    )))
    .bind(days)
    .bind(work)
    .bind(limit)
    .bind(group)
    .fetch_all(db)
    .await
}

pub async fn new_accounts<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
) -> sqlx::Result<Vec<(chrono::NaiveDate, i64)>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT (created_at AT TIME ZONE 'America/Sao_Paulo')::date AS day, count(*) FROM users \
         WHERE created_at >= ({TODAY} - ($1 - 1))::timestamp AT TIME ZONE 'America/Sao_Paulo' GROUP BY 1"
    )))
    .bind(days)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct SubscriptionDay {
    pub day: chrono::NaiveDate,
    /// Paid, new or renewed.
    pub sold: i64,
    /// The access that was bought ended and nothing followed it.
    pub ended: i64,
    pub refunded: i64,
}

/// Only the days when something happened.
pub async fn subscriptions<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
) -> sqlx::Result<Vec<SubscriptionDay>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "WITH e AS ( \
           SELECT paid_at AS at, 1 AS sold, 0 AS ended, 0 AS refunded FROM orders WHERE paid_at IS NOT NULL \
           UNION ALL SELECT refunded_at, 0, 0, 1 FROM orders WHERE refunded_at IS NOT NULL \
           UNION ALL SELECT p.ends_at, 0, 1, 0 FROM access_periods p JOIN orders o ON o.id = p.order_id \
             WHERE o.status = 'paid' AND p.ends_at <= now() AND NOT EXISTS ( \
               SELECT 1 FROM access_periods n WHERE n.user_id = p.user_id AND n.ends_at > p.ends_at \
                 AND n.starts_at <= p.ends_at + interval '1 day')) \
         SELECT (at AT TIME ZONE 'America/Sao_Paulo')::date AS day, sum(sold)::bigint AS sold, \
           sum(ended)::bigint AS ended, sum(refunded)::bigint AS refunded FROM e \
         WHERE at >= ({TODAY} - ($1 - 1))::timestamp AT TIME ZONE 'America/Sao_Paulo' GROUP BY 1"
    )))
    .bind(days)
    .fetch_all(db)
    .await
}
