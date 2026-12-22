//! Aggregated indicators for the administration dashboard.

use domain::Timestamp;
use sqlx::PgExecutor;
use uuid::Uuid;

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct Totals {
    pub works_published: i64,
    pub works_draft: i64,
    pub works_archived: i64,
    pub works_deleted: i64,
    pub chapters_published: i64,
    pub chapters_draft: i64,
    pub chapters_deleted: i64,
    pub pages: i64,
    pub media_bytes: i64,
    pub media_pending_gc: i64,
    pub users_total: i64,
    pub users_active: i64,
    pub users_suspended: i64,
    pub users_new_7d: i64,
    pub readers_active_7d: i64,
    pub sessions_active: i64,
}

pub async fn totals<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Totals> {
    sqlx::query_as::<_, Totals>(
        "SELECT \
           (SELECT count(*) FROM works WHERE deleted_at IS NULL AND publication_status = 'published') AS works_published, \
           (SELECT count(*) FROM works WHERE deleted_at IS NULL AND publication_status = 'draft') AS works_draft, \
           (SELECT count(*) FROM works WHERE deleted_at IS NULL AND publication_status = 'archived') AS works_archived, \
           (SELECT count(*) FROM works WHERE deleted_at IS NOT NULL) AS works_deleted, \
           (SELECT count(*) FROM chapters WHERE deleted_at IS NULL AND publication_status = 'published') AS chapters_published, \
           (SELECT count(*) FROM chapters WHERE deleted_at IS NULL AND publication_status = 'draft') AS chapters_draft, \
           (SELECT count(*) FROM chapters WHERE deleted_at IS NOT NULL) AS chapters_deleted, \
           (SELECT count(*) FROM pages) AS pages, \
           (SELECT COALESCE(sum(byte_size), 0)::bigint FROM media WHERE deleted_at IS NULL) AS media_bytes, \
           (SELECT count(*) FROM media WHERE deleted_at IS NOT NULL) AS media_pending_gc, \
           (SELECT count(*) FROM users) AS users_total, \
           (SELECT count(*) FROM users WHERE status = 'active') AS users_active, \
           (SELECT count(*) FROM users WHERE status <> 'active') AS users_suspended, \
           (SELECT count(*) FROM users WHERE created_at > now() - interval '7 days') AS users_new_7d, \
           (SELECT count(DISTINCT user_id) FROM reading_history WHERE last_read_at > now() - interval '7 days') AS readers_active_7d, \
           (SELECT count(*) FROM sessions WHERE revoked_at IS NULL AND refresh_expires_at > now()) AS sessions_active",
    )
    .fetch_one(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DailyActivity {
    pub day: chrono::NaiveDate,
    pub new_users: i64,
    pub chapters_published: i64,
    pub active_readers: i64,
}

/// One row per day for the last `days` days (oldest first), zero-filled.
pub async fn daily_activity<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
) -> sqlx::Result<Vec<DailyActivity>> {
    // Range predicates (not per-row date casts) so the created_at /
    // published_at / last_read_at indexes are used; one grouped scan per table.
    sqlx::query_as::<_, DailyActivity>(
        "WITH bounds AS (SELECT ((now() AT TIME ZONE 'UTC')::date - ($1 - 1)) AS first_day), \
              since AS (SELECT (first_day::timestamp AT TIME ZONE 'UTC') AS ts FROM bounds) \
         SELECT d.day, coalesce(u.n, 0) AS new_users, coalesce(c.n, 0) AS chapters_published, \
                coalesce(h.n, 0) AS active_readers \
         FROM (SELECT generate_series(first_day, (now() AT TIME ZONE 'UTC')::date, interval '1 day')::date AS day FROM bounds) d \
         LEFT JOIN (SELECT (created_at AT TIME ZONE 'UTC')::date AS day, count(*) AS n FROM users \
                    WHERE created_at >= (SELECT ts FROM since) GROUP BY 1) u ON u.day = d.day \
         LEFT JOIN (SELECT (published_at AT TIME ZONE 'UTC')::date AS day, count(*) AS n FROM chapters \
                    WHERE deleted_at IS NULL AND publication_status = 'published' \
                      AND published_at >= (SELECT ts FROM since) GROUP BY 1) c ON c.day = d.day \
         LEFT JOIN (SELECT (last_read_at AT TIME ZONE 'UTC')::date AS day, count(DISTINCT user_id) AS n FROM reading_history \
                    WHERE last_read_at >= (SELECT ts FROM since) GROUP BY 1) h ON h.day = d.day \
         ORDER BY d.day",
    )
    .bind(days)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UpcomingChapter {
    pub id: Uuid,
    pub work_id: Uuid,
    pub work_title: String,
    pub number: f64,
    pub title: String,
    pub scheduled_at: Timestamp,
}

/// Next scheduled publications, soonest first.
pub async fn upcoming_chapters<'e>(
    db: impl PgExecutor<'e>,
    limit: i64,
) -> sqlx::Result<Vec<UpcomingChapter>> {
    sqlx::query_as::<_, UpcomingChapter>(
        "SELECT c.id, c.work_id, w.title AS work_title, c.number, c.title, c.scheduled_at \
         FROM chapters c JOIN works w ON w.id = c.work_id \
         WHERE c.scheduled_at IS NOT NULL AND c.deleted_at IS NULL \
           AND c.publication_status = 'draft' AND w.deleted_at IS NULL \
         ORDER BY c.scheduled_at, c.position, c.id LIMIT $1",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TopWork {
    pub id: Uuid,
    pub title: String,
    pub slug: String,
    pub view_count: i64,
    pub favorites: i64,
    pub last_chapter_at: Option<Timestamp>,
    pub cover_media_id: Option<Uuid>,
}

pub async fn top_works<'e>(db: impl PgExecutor<'e>, limit: i64) -> sqlx::Result<Vec<TopWork>> {
    sqlx::query_as::<_, TopWork>(
        "SELECT w.id, w.title, w.slug, w.view_count, \
           (SELECT count(*) FROM favorites f WHERE f.work_id = w.id) AS favorites, w.last_chapter_at, \
           w.cover_media_id \
         FROM works w WHERE w.deleted_at IS NULL ORDER BY w.view_count DESC, w.id DESC LIMIT $1",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}
