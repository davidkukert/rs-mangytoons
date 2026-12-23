//! Per-user data: library, favorites, reading progress, history and stats.
//! Every query is scoped by `user_id`; callers pass the authenticated user.

use sqlx::AssertSqlSafe;
use std::collections::HashMap;

use domain::library::{Favorite, HistoryEntry, LibraryEntry, LibraryStatus, ReadingProgress};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use domain::Timestamp;

/// Works visible to readers (joined as `w`).
pub(super) const VISIBLE_WORK: &str =
    "w.deleted_at IS NULL AND w.publication_status = 'published' AND NOT w.off_air";
/// Chapters visible to readers (joined as `c`).
pub(super) const VISIBLE_CHAPTER: &str =
    "c.deleted_at IS NULL AND c.publication_status = 'published'";

const PROGRESS_COLUMNS: &str =
    "rp.user_id, rp.work_id, rp.chapter_id, rp.page_number, rp.completed, \
    rp.client_updated_at, rp.device_id, rp.version, rp.updated_at";

// ----- library ---------------------------------------------------------------

pub async fn upsert_entry<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Uuid,
    status: LibraryStatus,
) -> sqlx::Result<LibraryEntry> {
    sqlx::query_as::<_, LibraryEntry>(
        "INSERT INTO library_entries AS l (user_id, work_id, status) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, work_id) DO UPDATE SET status = EXCLUDED.status, \
           updated_at = CASE WHEN l.status = EXCLUDED.status THEN l.updated_at ELSE now() END \
         RETURNING user_id, work_id, status, added_at, updated_at",
    )
    .bind(user_id)
    .bind(work_id)
    .bind(status)
    .fetch_one(db)
    .await
}

pub async fn remove_entry<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Uuid,
) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM library_entries WHERE user_id = $1 AND work_id = $2")
        .bind(user_id)
        .bind(work_id)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

/// Entries whose work is still visible, newest change first; keyset on
/// `(updated_at, work_id)`.
/// Ordering options for the library. Each one is keyset-paginated on
/// `(sort expression, work id)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    /// Most recently changed entry first.
    #[default]
    UpdatedDesc,
    TitleAsc,
    /// Works with the newest published chapter first.
    LatestChapter,
}

impl LibrarySort {
    /// (SQL expression, SQL cast type for the cursor value, descending?)
    fn spec(self) -> (&'static str, &'static str, bool) {
        match self {
            LibrarySort::UpdatedDesc => ("l.updated_at", "timestamptz", true),
            LibrarySort::TitleAsc => ("lower(w.title)", "text", false),
            LibrarySort::LatestChapter => (
                "COALESCE(w.last_chapter_at, 'epoch'::timestamptz)",
                "timestamptz",
                true,
            ),
        }
    }
}

/// A library entry together with the text form of its sort key (for cursors).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SortedEntry {
    #[sqlx(flatten)]
    pub entry: LibraryEntry,
    pub sort_key: String,
}

pub async fn list_entries<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    status: Option<LibraryStatus>,
    sort: LibrarySort,
    after: Option<(String, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<SortedEntry>> {
    let (expr, cast, desc) = sort.spec();
    let (op, dir) = if desc { ("<", "DESC") } else { (">", "ASC") };
    sqlx::query_as::<_, SortedEntry>(AssertSqlSafe(format!(
        "SELECT l.user_id, l.work_id, l.status, l.added_at, l.updated_at, ({expr})::text AS sort_key \
         FROM library_entries l JOIN works w ON w.id = l.work_id \
         WHERE l.user_id = $1 AND {VISIBLE_WORK} AND ($2::text IS NULL OR l.status = $2) \
           AND ($3::text IS NULL OR ({expr}, l.work_id) {op} ($3::{cast}, $4)) \
         ORDER BY {expr} {dir}, l.work_id {dir} LIMIT $5"
    )))
    .bind(user_id)
    .bind(status)
    .bind(after.as_ref().map(|a| a.0.clone()))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count_entries<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    status: Option<LibraryStatus>,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM library_entries l JOIN works w ON w.id = l.work_id \
         WHERE l.user_id = $1 AND {VISIBLE_WORK} AND ($2::text IS NULL OR l.status = $2)"
    )))
    .bind(user_id)
    .bind(status)
    .fetch_one(db)
    .await
}

pub async fn entries_for<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_ids: &[Uuid],
) -> sqlx::Result<Vec<LibraryEntry>> {
    sqlx::query_as::<_, LibraryEntry>(
        "SELECT user_id, work_id, status, added_at, updated_at FROM library_entries \
         WHERE user_id = $1 AND work_id = ANY($2)",
    )
    .bind(user_id)
    .bind(work_ids)
    .fetch_all(db)
    .await
}

// ----- favorites -------------------------------------------------------------

/// Idempotent: favoriting twice keeps the original timestamp.
pub async fn add_favorite<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Uuid,
) -> sqlx::Result<Favorite> {
    sqlx::query_as::<_, Favorite>(
        "WITH ins AS (INSERT INTO favorites (user_id, work_id) VALUES ($1, $2) ON CONFLICT DO NOTHING \
           RETURNING user_id, work_id, created_at) \
         SELECT * FROM ins UNION ALL \
         SELECT user_id, work_id, created_at FROM favorites WHERE user_id = $1 AND work_id = $2 LIMIT 1",
    )
    .bind(user_id)
    .bind(work_id)
    .fetch_one(db)
    .await
}

pub async fn remove_favorite<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Uuid,
) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM favorites WHERE user_id = $1 AND work_id = $2")
        .bind(user_id)
        .bind(work_id)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn list_favorites<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Favorite>> {
    sqlx::query_as::<_, Favorite>(AssertSqlSafe(format!(
        "SELECT f.user_id, f.work_id, f.created_at FROM favorites f JOIN works w ON w.id = f.work_id \
         WHERE f.user_id = $1 AND {VISIBLE_WORK} \
           AND ($2::timestamptz IS NULL OR (f.created_at, f.work_id) < ($2, $3)) \
         ORDER BY f.created_at DESC, f.work_id DESC LIMIT $4"
    )))
    .bind(user_id)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count_favorites<'e>(db: impl PgExecutor<'e>, user_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM favorites f JOIN works w ON w.id = f.work_id WHERE f.user_id = $1 AND {VISIBLE_WORK}"
    )))
    .bind(user_id)
    .fetch_one(db)
    .await
}

pub async fn favorites_for<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_ids: &[Uuid],
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT work_id FROM favorites WHERE user_id = $1 AND work_id = ANY($2)")
        .bind(user_id)
        .bind(work_ids)
        .fetch_all(db)
        .await
}

/// Number of users who favorited each work (batch).
pub async fn favorite_counts<'e>(
    db: impl PgExecutor<'e>,
    work_ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, i64>> {
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT work_id, count(*) FROM favorites WHERE work_id = ANY($1) GROUP BY work_id",
    )
    .bind(work_ids)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

// ----- reading progress --------------------------------------------------------

pub async fn lock_progress(
    conn: &mut PgConnection,
    user_id: Uuid,
    work_id: Uuid,
) -> sqlx::Result<Option<ReadingProgress>> {
    sqlx::query_as::<_, ReadingProgress>(AssertSqlSafe(format!(
        "SELECT {PROGRESS_COLUMNS} FROM reading_progress rp WHERE rp.user_id = $1 AND rp.work_id = $2 FOR UPDATE"
    )))
    .bind(user_id)
    .bind(work_id)
    .fetch_optional(conn)
    .await
}

pub struct ProgressWrite<'a> {
    pub user_id: Uuid,
    pub work_id: Uuid,
    pub chapter_id: Uuid,
    pub page_number: i32,
    pub completed: bool,
    pub client_updated_at: Timestamp,
    pub device_id: Option<&'a str>,
}

/// Writes progress unless a newer client update is already stored (the
/// database guard protects against concurrent first writes). Returns `None`
/// when the stored row is newer.
pub async fn write_progress(
    conn: &mut PgConnection,
    p: &ProgressWrite<'_>,
) -> sqlx::Result<Option<ReadingProgress>> {
    sqlx::query_as::<_, ReadingProgress>(AssertSqlSafe(format!(
        "INSERT INTO reading_progress AS rp (user_id, work_id, chapter_id, page_number, completed, \
           client_updated_at, device_id) VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (user_id, work_id) DO UPDATE SET chapter_id = EXCLUDED.chapter_id, \
           page_number = EXCLUDED.page_number, completed = EXCLUDED.completed, \
           client_updated_at = EXCLUDED.client_updated_at, device_id = EXCLUDED.device_id, \
           version = rp.version + 1, updated_at = now() \
         WHERE EXCLUDED.client_updated_at >= rp.client_updated_at \
         RETURNING {PROGRESS_COLUMNS}"
    )))
    .bind(p.user_id)
    .bind(p.work_id)
    .bind(p.chapter_id)
    .bind(p.page_number)
    .bind(p.completed)
    .bind(p.client_updated_at)
    .bind(p.device_id)
    .fetch_optional(conn)
    .await
}

pub async fn progress_for<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_ids: &[Uuid],
) -> sqlx::Result<Vec<ReadingProgress>> {
    sqlx::query_as::<_, ReadingProgress>(AssertSqlSafe(format!(
        "SELECT {PROGRESS_COLUMNS} FROM reading_progress rp WHERE rp.user_id = $1 AND rp.work_id = ANY($2)"
    )))
    .bind(user_id)
    .bind(work_ids)
    .fetch_all(db)
    .await
}

/// Most recently read works whose progress points at a visible chapter.
pub async fn recent_progress<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<ReadingProgress>> {
    sqlx::query_as::<_, ReadingProgress>(AssertSqlSafe(format!(
        "SELECT {PROGRESS_COLUMNS} FROM reading_progress rp \
         JOIN works w ON w.id = rp.work_id JOIN chapters c ON c.id = rp.chapter_id \
         WHERE rp.user_id = $1 AND {VISIBLE_WORK} AND {VISIBLE_CHAPTER} \
         ORDER BY rp.client_updated_at DESC, rp.work_id DESC LIMIT $2"
    )))
    .bind(user_id)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn delete_progress<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Uuid,
) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM reading_progress WHERE user_id = $1 AND work_id = $2")
        .bind(user_id)
        .bind(work_id)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

// ----- history -----------------------------------------------------------------

/// What changed with a read, for the counters.
#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct Recorded {
    /// The first time this person reads the chapter.
    pub first: bool,
    /// The first time today.
    pub first_today: bool,
    /// It wasn't finished before.
    pub finished: bool,
}

/// Records a read of a chapter. `completed` is sticky. With `current = false`
/// (a stale update that lost the progress conflict) an existing entry keeps
/// its page and timestamp.
pub async fn record_history(
    conn: &mut PgConnection,
    user_id: Uuid,
    work_id: Uuid,
    chapter_id: Uuid,
    page_number: i32,
    completed: bool,
    current: bool,
) -> sqlx::Result<Recorded> {
    // `old` is read before the write, as part of the same statement
    sqlx::query_as(
        "WITH old AS (SELECT completed, last_read_at FROM reading_history \
                      WHERE user_id = $1 AND chapter_id = $2), \
         new AS (INSERT INTO reading_history AS h (user_id, chapter_id, work_id, page_number, completed) \
           VALUES ($1, $2, $3, $4, $5) \
           ON CONFLICT (user_id, chapter_id) DO UPDATE SET \
             page_number = CASE WHEN $6 THEN EXCLUDED.page_number ELSE h.page_number END, \
             completed = h.completed OR EXCLUDED.completed, \
             last_read_at = CASE WHEN $6 THEN now() ELSE h.last_read_at END \
           RETURNING (xmax = 0) AS first) \
         SELECT new.first, \
           new.first OR ($6 AND (old.last_read_at AT TIME ZONE 'America/Sao_Paulo')::date \
             < (now() AT TIME ZONE 'America/Sao_Paulo')::date) IS TRUE AS first_today, \
           $5 AND (new.first OR NOT old.completed) IS TRUE AS finished \
         FROM new LEFT JOIN old ON true",
    )
    .bind(user_id)
    .bind(chapter_id)
    .bind(work_id)
    .bind(page_number)
    .bind(completed)
    .bind(current)
    .fetch_one(conn)
    .await
}

pub async fn increment_views(conn: &mut PgConnection, work_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE works SET view_count = view_count + 1 WHERE id = $1")
        .bind(work_id)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn list_history<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Option<Uuid>,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<HistoryEntry>> {
    sqlx::query_as::<_, HistoryEntry>(AssertSqlSafe(format!(
        "SELECT h.user_id, h.chapter_id, h.work_id, h.page_number, h.completed, h.first_read_at, h.last_read_at \
         FROM reading_history h JOIN works w ON w.id = h.work_id JOIN chapters c ON c.id = h.chapter_id \
         WHERE h.user_id = $1 AND {VISIBLE_WORK} AND {VISIBLE_CHAPTER} AND ($2::uuid IS NULL OR h.work_id = $2) \
           AND ($3::timestamptz IS NULL OR (h.last_read_at, h.chapter_id) < ($3, $4)) \
         ORDER BY h.last_read_at DESC, h.chapter_id DESC LIMIT $5"
    )))
    .bind(user_id)
    .bind(work_id)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count_history<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Option<Uuid>,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM reading_history h JOIN works w ON w.id = h.work_id JOIN chapters c ON c.id = h.chapter_id \
         WHERE h.user_id = $1 AND {VISIBLE_WORK} AND {VISIBLE_CHAPTER} AND ($2::uuid IS NULL OR h.work_id = $2)"
    )))
    .bind(user_id)
    .bind(work_id)
    .fetch_one(db)
    .await
}

pub async fn history_for_chapters<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    chapter_ids: &[Uuid],
) -> sqlx::Result<Vec<HistoryEntry>> {
    sqlx::query_as::<_, HistoryEntry>(
        "SELECT user_id, chapter_id, work_id, page_number, completed, first_read_at, last_read_at \
         FROM reading_history WHERE user_id = $1 AND chapter_id = ANY($2)",
    )
    .bind(user_id)
    .bind(chapter_ids)
    .fetch_all(db)
    .await
}

/// Deletes history (all, or of one work). Returns the number of rows removed.
pub async fn clear_history<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Option<Uuid>,
) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "DELETE FROM reading_history WHERE user_id = $1 AND ($2::uuid IS NULL OR work_id = $2)",
    )
    .bind(user_id)
    .bind(work_id)
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

// ----- stats & recommendations ---------------------------------------------------

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct ReadingStats {
    pub chapters_completed: i64,
    pub chapters_started: i64,
    pub works_started: i64,
    pub pages_read: i64,
    pub favorites: i64,
    pub library_total: i64,
    pub reading: i64,
    pub plan_to_read: i64,
    pub completed: i64,
    pub on_hold: i64,
    pub dropped: i64,
    pub last_read_at: Option<Timestamp>,
    pub active_days_30: i64,
}

pub async fn stats<'e>(db: impl PgExecutor<'e>, user_id: Uuid) -> sqlx::Result<ReadingStats> {
    sqlx::query_as::<_, ReadingStats>(
        "SELECT \
           (SELECT count(*) FROM reading_history WHERE user_id = $1 AND completed) AS chapters_completed, \
           (SELECT count(*) FROM reading_history WHERE user_id = $1) AS chapters_started, \
           (SELECT count(DISTINCT work_id) FROM reading_history WHERE user_id = $1) AS works_started, \
           (SELECT COALESCE(sum(CASE WHEN h.completed THEN GREATEST(c.page_count, h.page_number) ELSE h.page_number END), 0)::bigint \
              FROM reading_history h JOIN chapters c ON c.id = h.chapter_id WHERE h.user_id = $1) AS pages_read, \
           (SELECT count(*) FROM favorites WHERE user_id = $1) AS favorites, \
           (SELECT count(*) FROM library_entries WHERE user_id = $1) AS library_total, \
           (SELECT count(*) FROM library_entries WHERE user_id = $1 AND status = 'reading') AS reading, \
           (SELECT count(*) FROM library_entries WHERE user_id = $1 AND status = 'plan_to_read') AS plan_to_read, \
           (SELECT count(*) FROM library_entries WHERE user_id = $1 AND status = 'completed') AS completed, \
           (SELECT count(*) FROM library_entries WHERE user_id = $1 AND status = 'on_hold') AS on_hold, \
           (SELECT count(*) FROM library_entries WHERE user_id = $1 AND status = 'dropped') AS dropped, \
           (SELECT max(last_read_at) FROM reading_history WHERE user_id = $1) AS last_read_at, \
           (SELECT count(DISTINCT (last_read_at AT TIME ZONE 'UTC')::date) FROM reading_history \
              WHERE user_id = $1 AND last_read_at > now() - interval '30 days') AS active_days_30",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Recommended {
    pub work_id: Uuid,
    /// What the user has that shares the most with it.
    pub because: Uuid,
    pub was_read: bool,
}

/// Visible works sharing genres/tags with what the user read, saved or
/// favorited, without the ones they have; ties broken by popularity. What was
/// dropped says nothing good about its genres. Works for adults only come to
/// who already has one.
pub async fn recommendations<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<Recommended>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "WITH known AS ( \
            SELECT work_id, false AS was_read FROM library_entries WHERE user_id = $1 \
            UNION ALL SELECT work_id, false FROM favorites WHERE user_id = $1 \
            UNION ALL SELECT work_id, true FROM reading_history WHERE user_id = $1), \
         liked AS ( \
            SELECT k.work_id, bool_or(k.was_read) AS was_read, bool_or(w.content_rating = 'mature') AS mature \
            FROM known k JOIN works w ON w.id = k.work_id \
            WHERE {VISIBLE_WORK} AND NOT EXISTS (SELECT 1 FROM library_entries l \
              WHERE l.user_id = $1 AND l.work_id = k.work_id AND l.status = 'dropped') \
            GROUP BY k.work_id), \
         terms AS ( \
            SELECT work_id, genre_id AS term, 2 AS weight FROM work_genres \
            UNION ALL SELECT work_id, tag_id, 1 FROM work_tags), \
         pairs AS ( \
            SELECT o.work_id, l.work_id AS because, l.was_read, sum(o.weight) AS common \
            FROM liked l JOIN terms m ON m.work_id = l.work_id JOIN terms o ON o.term = m.term \
            GROUP BY o.work_id, l.work_id, l.was_read) \
         SELECT w.id AS work_id, \
           (array_agg(p.because ORDER BY p.common DESC, p.was_read DESC, p.because))[1] AS because, \
           (array_agg(p.was_read ORDER BY p.common DESC, p.was_read DESC, p.because))[1] AS was_read \
         FROM pairs p JOIN works w ON w.id = p.work_id \
         WHERE {VISIBLE_WORK} AND w.id NOT IN (SELECT work_id FROM known) \
           AND (w.content_rating <> 'mature' OR EXISTS (SELECT 1 FROM liked WHERE mature)) \
           AND NOT EXISTS (SELECT 1 FROM users WHERE id = $1 AND preferences -> 'recommendations' = 'false') \
         GROUP BY w.id ORDER BY sum(p.common) DESC, w.view_count DESC, w.id DESC LIMIT $2"
    )))
    .bind(user_id)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn popular<'e>(db: impl PgExecutor<'e>, limit: i64) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM works WHERE deleted_at IS NULL AND publication_status = 'published' AND NOT off_air \
         ORDER BY view_count DESC, id DESC LIMIT $1",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}
