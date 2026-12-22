//! Reader ratings and the reading performance of a work.

use sqlx::PgExecutor;
use uuid::Uuid;

/// Creates or changes the rating (the totals on the work follow by trigger).
pub async fn upsert<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Uuid,
    score: i16,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO ratings AS r (user_id, work_id, score) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, work_id) DO UPDATE SET score = EXCLUDED.score, updated_at = now() \
         WHERE r.score <> EXCLUDED.score",
    )
    .bind(user_id)
    .bind(work_id)
    .bind(score)
    .execute(db)
    .await
    .map(|_| ())
}

pub async fn remove<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query("DELETE FROM ratings WHERE user_id = $1 AND work_id = $2")
        .bind(user_id)
        .bind(work_id)
        .execute(db)
        .await
        .map(|r| r.rows_affected() > 0)
}

/// The reader's scores and whether they may rate, for several works:
/// `(work, score, finished a chapter)`.
pub async fn states_for<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_ids: &[Uuid],
) -> sqlx::Result<Vec<(Uuid, Option<i16>, bool)>> {
    sqlx::query_as(
        "SELECT w.id, r.score, EXISTS (SELECT 1 FROM reading_history h \
           WHERE h.user_id = $1 AND h.work_id = w.id AND h.completed) \
         FROM unnest($2::uuid[]) AS w (id) \
         LEFT JOIN ratings r ON r.user_id = $1 AND r.work_id = w.id",
    )
    .bind(user_id)
    .bind(work_ids)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WorkTotals {
    pub readers: i64,
    pub readers_30d: i64,
    pub favorites: i64,
    pub reading: i64,
    pub plan_to_read: i64,
    pub completed: i64,
    pub on_hold: i64,
    pub dropped: i64,
}

pub async fn work_totals<'e>(db: impl PgExecutor<'e>, work_id: Uuid) -> sqlx::Result<WorkTotals> {
    sqlx::query_as::<_, WorkTotals>(
        "SELECT h.*, f.*, l.* FROM \
           (SELECT count(DISTINCT user_id) AS readers, \
                   count(DISTINCT user_id) FILTER (WHERE last_read_at > now() - interval '30 days') AS readers_30d \
            FROM reading_history WHERE work_id = $1) h, \
           (SELECT count(*) AS favorites FROM favorites WHERE work_id = $1) f, \
           (SELECT count(*) FILTER (WHERE status = 'reading') AS reading, \
                   count(*) FILTER (WHERE status = 'plan_to_read') AS plan_to_read, \
                   count(*) FILTER (WHERE status = 'completed') AS completed, \
                   count(*) FILTER (WHERE status = 'on_hold') AS on_hold, \
                   count(*) FILTER (WHERE status = 'dropped') AS dropped \
            FROM library_entries WHERE work_id = $1) l",
    )
    .bind(work_id)
    .fetch_one(db)
    .await
}

/// Number of ratings of each score, from 1 to 10.
pub async fn distribution<'e>(db: impl PgExecutor<'e>, work_id: Uuid) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "SELECT count(r.score) FROM generate_series(1, 10) s (score) \
         LEFT JOIN ratings r ON r.work_id = $1 AND r.score = s.score \
         GROUP BY s.score ORDER BY s.score",
    )
    .bind(work_id)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChapterReaders {
    pub id: Uuid,
    pub number: f64,
    pub title: String,
    pub readers: i64,
    pub finished: i64,
    /// Readers whose position has been here for a while, with more to read.
    pub stopped: i64,
}

/// Readers of each published chapter, in reading order.
pub async fn chapter_readers<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
    idle_days: i32,
) -> sqlx::Result<Vec<ChapterReaders>> {
    sqlx::query_as::<_, ChapterReaders>(
        "WITH c AS (SELECT id, number, title, \
                      row_number() OVER w AS n, lead(id) OVER w IS NULL AS last \
                    FROM chapters WHERE work_id = $1 AND deleted_at IS NULL AND publication_status = 'published' \
                    WINDOW w AS (ORDER BY position, id)) \
         SELECT c.id, c.number, c.title, coalesce(h.readers, 0) AS readers, \
                coalesce(h.finished, 0) AS finished, coalesce(p.stopped, 0) AS stopped \
         FROM c \
         LEFT JOIN (SELECT chapter_id, count(*) AS readers, count(*) FILTER (WHERE completed) AS finished \
                    FROM reading_history WHERE work_id = $1 GROUP BY 1) h ON h.chapter_id = c.id \
         LEFT JOIN (SELECT p.chapter_id, count(*) AS stopped FROM reading_progress p JOIN c ON c.id = p.chapter_id \
                    WHERE p.work_id = $1 AND NOT (c.last AND p.completed) \
                      AND p.updated_at < now() - make_interval(days => $2) GROUP BY 1) p ON p.chapter_id = c.id \
         ORDER BY c.n",
    )
    .bind(work_id)
    .bind(idle_days)
    .fetch_all(db)
    .await
}
