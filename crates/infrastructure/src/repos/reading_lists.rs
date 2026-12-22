use std::collections::HashMap;

use domain::{
    catalog::Work,
    comment::{fold_words, CommentReason},
    notification::{NotificationChannel, NotificationKind, NotificationTopic},
    reading_list::ReadingList,
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

use super::{profiles::OPEN, showcase::PUBLIC_WORK, works::WORK_COLUMNS};

const COLUMNS: &str = "l.id, l.user_id, l.title, l.description, l.is_public, l.version, l.words, \
    l.approved_version, l.refused_at, l.hidden_at, l.queued_at, l.created_at, l.updated_at, \
    l.published_at, l.like_count, l.comments_enabled";
/// Anyone can open it now.
pub(super) const LISTED: &str = "(l.is_public AND l.hidden_at IS NULL \
      AND (cardinality(l.words) = 0 OR l.approved_version IS NOT DISTINCT FROM l.version) \
      AND (SELECT lists_enabled FROM comment_settings) \
      AND EXISTS (SELECT 1 FROM users o WHERE o.id = l.user_id AND o.status = 'active' AND o.deleted_at IS NULL))";

/// It has something to read.
fn readable() -> String {
    format!(
        "EXISTS (SELECT 1 FROM reading_list_works lw JOIN works w ON w.id = lw.work_id \
          WHERE lw.list_id = l.id AND {PUBLIC_WORK})"
    )
}

/// The most recently changed first.
pub async fn of_user<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Vec<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed FROM reading_lists l WHERE l.user_id = $1 ORDER BY l.updated_at DESC, l.id"
    )))
    .bind(user)
    .fetch_all(db)
    .await
}

pub async fn find<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed FROM reading_lists l WHERE l.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Changes to one list wait for each other.
pub async fn lock<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed FROM reading_lists l WHERE l.id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// How many lists the user has; new ones wait until the transaction ends.
pub async fn lock_and_count(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<i64> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('reading-lists:' || $1::text, 0))")
        .bind(user)
        .execute(&mut *conn)
        .await?;
    sqlx::query_scalar("SELECT count(*) FROM reading_lists WHERE user_id = $1")
        .bind(user)
        .fetch_one(conn)
        .await
}

pub async fn insert<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    title: &str,
    description: &str,
) -> sqlx::Result<ReadingList> {
    sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO reading_lists AS l (id, user_id, title, description, search_text) VALUES ($1, $2, $3, $4, $5) \
         RETURNING {COLUMNS}, {LISTED} AS listed"
    )))
    .bind(domain::new_id())
    .bind(user)
    .bind(title)
    .bind(description)
    .bind(fold_words(title))
    .fetch_one(db)
    .await
}

/// New texts, with the banned words found in them.
pub async fn update<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    title: &str,
    description: &str,
    words: &[String],
) -> sqlx::Result<ReadingList> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE reading_lists l SET title = $2, description = $3, words = $4, search_text = $5, \
           version = version + 1, updated_at = now() \
         WHERE l.id = $1 RETURNING {COLUMNS}, {LISTED} AS listed"
    )))
    .bind(id)
    .bind(title)
    .bind(description)
    .bind(words)
    .bind(fold_words(title))
    .fetch_one(db)
    .await
}

pub async fn touch<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<ReadingList> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE reading_lists l SET updated_at = now() WHERE l.id = $1 RETURNING {COLUMNS}, {LISTED} AS listed"
    )))
    .bind(id)
    .fetch_one(db)
    .await
}

pub async fn delete<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM reading_lists WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Every work of the list, also the ones readers can't open now.
pub async fn size<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM reading_list_works WHERE list_id = $1")
        .bind(id)
        .fetch_one(db)
        .await
}

/// Puts the work at the end. `false` when it was there already.
pub async fn add<'e>(db: impl PgExecutor<'e>, id: Uuid, work: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "INSERT INTO reading_list_works (list_id, work_id, position) \
         SELECT $1, $2, COALESCE(max(position), 0) + 1 FROM reading_list_works WHERE list_id = $1 \
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(work)
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn remove<'e>(db: impl PgExecutor<'e>, id: Uuid, work: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM reading_list_works WHERE list_id = $1 AND work_id = $2")
        .bind(id)
        .bind(work)
        .execute(db)
        .await?;
    Ok(r.rows_affected() == 1)
}

/// The given works first, in this order; any other keeps its place after them.
pub async fn reorder<'e>(db: impl PgExecutor<'e>, id: Uuid, works: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE reading_list_works lw SET position = x.n FROM ( \
           SELECT i.work_id, row_number() OVER (ORDER BY o.n NULLS LAST, i.position, i.work_id)::int AS n \
           FROM reading_list_works i LEFT JOIN unnest($2::uuid[]) WITH ORDINALITY AS o(work_id, n) \
             ON o.work_id = i.work_id WHERE i.list_id = $1 \
         ) x WHERE lw.list_id = $1 AND lw.work_id = x.work_id",
    )
    .bind(id)
    .bind(works)
    .execute(db)
    .await?;
    Ok(())
}

/// Works readers can open, in the order of the list; keyset on `(position, id)`.
pub async fn works<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    after: Option<(i32, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<(i32, Work)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        position: i32,
        #[sqlx(flatten)]
        work: Work,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT lw.position, {WORK_COLUMNS} FROM reading_list_works lw JOIN works w ON w.id = lw.work_id \
         WHERE lw.list_id = $1 AND {PUBLIC_WORK} \
           AND ($2::int IS NULL OR (lw.position, lw.work_id) > ($2, $3)) \
         ORDER BY lw.position, lw.work_id LIMIT $4"
    )))
    .bind(id)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.position, r.work)).collect())
}

/// Readable works of each list: the first `limit` and how many there are.
pub async fn previews<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
    limit: i64,
) -> sqlx::Result<HashMap<Uuid, (i64, Vec<Work>)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        list_id: Uuid,
        total: i64,
        #[sqlx(flatten)]
        work: Work,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT x.list_id, x.total, {WORK_COLUMNS} FROM ( \
           SELECT lw.list_id, lw.work_id, count(*) OVER (PARTITION BY lw.list_id) AS total, \
             row_number() OVER (PARTITION BY lw.list_id ORDER BY lw.position, lw.work_id) AS n \
           FROM reading_list_works lw JOIN works w ON w.id = lw.work_id \
           WHERE lw.list_id = ANY($1) AND {PUBLIC_WORK} \
         ) x JOIN works w ON w.id = x.work_id WHERE x.n <= $2 ORDER BY x.list_id, x.n"
    )))
    .bind(ids)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, (i64, Vec<Work>)> = HashMap::new();
    for r in rows {
        let e = out.entry(r.list_id).or_insert((r.total, Vec::new()));
        e.1.push(r.work);
    }
    Ok(out)
}

/// Which of the lists the user can edit have the work.
pub async fn with_work<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    work: Uuid,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT l.id FROM reading_lists l JOIN reading_list_works lw ON lw.list_id = l.id \
         WHERE lw.work_id = $2 AND (l.user_id = $1 OR (l.hidden_at IS NULL \
           AND EXISTS (SELECT 1 FROM list_members m WHERE m.list_id = l.id AND m.user_id = $1)))",
    )
    .bind(user)
    .bind(work)
    .fetch_all(db)
    .await
}

// ----- public lists --------------------------------------------------------------

pub async fn by_ids<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<Vec<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed FROM reading_lists l WHERE l.id = ANY($1)"
    )))
    .bind(ids)
    .fetch_all(db)
    .await
}

pub async fn set_public<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    public: bool,
    words: &[String],
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE reading_lists SET is_public = $2, words = $3, refused_at = NULL, \
           published_at = CASE WHEN $2 THEN COALESCE(published_at, now()) ELSE published_at END \
         WHERE id = $1",
    )
    .bind(id)
    .bind(public)
    .bind(words)
    .execute(db)
    .await?;
    Ok(())
}

/// Puts the list in the moderators' queue or takes it out, as it is now. Goes
/// after every change of its texts, visibility or reports.
pub async fn requeue<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<ReadingList> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE reading_lists l SET queued_at = CASE WHEN l.is_public AND l.hidden_at IS NULL AND ( \
             (cardinality(l.words) > 0 AND l.approved_version IS DISTINCT FROM l.version) \
             OR EXISTS (SELECT 1 FROM list_reports r WHERE r.list_id = l.id AND r.closed_at IS NULL)) \
           THEN COALESCE(l.queued_at, now()) END \
         WHERE l.id = $1 RETURNING {COLUMNS}, {LISTED} AS listed"
    )))
    .bind(id)
    .fetch_one(db)
    .await
}

/// Accepts the current texts, whether it was waiting, reported or hidden.
pub async fn approve<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE reading_lists SET approved_version = version, hidden_at = NULL WHERE id = $1",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn refuse<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE reading_lists SET is_public = false, refused_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn hide<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE reading_lists SET hidden_at = COALESCE(hidden_at, now()) WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// One report per person and version of the texts.
pub async fn add_report<'e>(
    db: impl PgExecutor<'e>,
    list: &ReadingList,
    user: Uuid,
    reason: CommentReason,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO list_reports AS r (list_id, user_id, reason, version) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (list_id, user_id) DO UPDATE \
           SET reason = $3, version = $4, created_at = now(), closed_at = NULL WHERE r.version <> $4",
    )
    .bind(list.id)
    .bind(user)
    .bind(reason)
    .bind(list.version)
    .execute(db)
    .await?;
    Ok(())
}

/// The user reported the list as it is now.
pub async fn reported<'e>(
    db: impl PgExecutor<'e>,
    list: &ReadingList,
    user: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM list_reports WHERE list_id = $1 AND user_id = $2 AND version = $3)",
    )
    .bind(list.id)
    .bind(user)
    .bind(list.version)
    .fetch_one(db)
    .await
}

pub async fn close_reports<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE list_reports SET closed_at = now() WHERE list_id = $1 AND closed_at IS NULL",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn open_reports<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Vec<(CommentReason, i64)>>> {
    let rows: Vec<(Uuid, CommentReason, i64)> = sqlx::query_as(
        "SELECT list_id, reason, count(*) FROM list_reports \
         WHERE list_id = ANY($1) AND closed_at IS NULL \
         GROUP BY list_id, reason ORDER BY count(*) DESC, reason",
    )
    .bind(ids)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<(CommentReason, i64)>> = HashMap::new();
    for (id, reason, n) in rows {
        out.entry(id).or_default().push((reason, n));
    }
    Ok(out)
}

/// A list with what a moderator needs to decide.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct QueuedList {
    #[sqlx(flatten)]
    pub list: ReadingList,
    pub display_name: String,
    pub username: String,
    pub suspended: bool,
}

/// The queue, oldest first, or what is hidden, latest first.
pub async fn queue<'e>(
    db: impl PgExecutor<'e>,
    hidden: bool,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<QueuedList>> {
    let (at, cmp, order) = if hidden {
        ("l.hidden_at", "<", "DESC")
    } else {
        ("l.queued_at", ">", "ASC")
    };
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed, u.display_name, u.username, \
           EXISTS (SELECT 1 FROM comment_suspensions s WHERE s.user_id = l.user_id AND (s.until IS NULL OR s.until > now())) AS suspended \
         FROM reading_lists l JOIN users u ON u.id = l.user_id \
         WHERE {at} IS NOT NULL AND ($1::timestamptz IS NULL OR ({at}, l.id) {cmp} ($1, $2)) \
         ORDER BY {at} {order}, l.id {order} LIMIT $3"
    )))
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn queue_total<'e>(db: impl PgExecutor<'e>, hidden: bool) -> sqlx::Result<i64> {
    let at = if hidden { "hidden_at" } else { "queued_at" };
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM reading_lists WHERE {at} IS NOT NULL"
    )))
    .fetch_one(db)
    .await
}

pub async fn enabled<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT lists_enabled FROM comment_settings")
        .fetch_one(db)
        .await
}

/// Returns whether it changed.
pub async fn set_enabled<'e>(db: impl PgExecutor<'e>, on: bool) -> sqlx::Result<bool> {
    let r = sqlx::query("UPDATE comment_settings SET lists_enabled = $1 WHERE lists_enabled <> $1")
        .bind(on)
        .execute(db)
        .await?;
    Ok(r.rows_affected() == 1)
}

/// Tells the followers of its owner, the first time the list is public with
/// something to read. Goes after every change that can make it so.
pub async fn announce<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    let readable = readable();
    sqlx::query(AssertSqlSafe(format!(
        "WITH a AS (UPDATE reading_lists l SET announced_at = now() \
           WHERE l.id = $1 AND l.announced_at IS NULL AND {LISTED} AND {readable} RETURNING l.id, l.user_id) \
         INSERT INTO user_notices (user_id, kind, list_id) \
         SELECT f.follower_id, $2, a.id FROM a JOIN follows f ON f.user_id = a.user_id \
         JOIN profiles p ON p.user_id = a.user_id AND p.show_lists AND {OPEN} \
         WHERE NOT EXISTS (SELECT 1 FROM user_blocks b WHERE b.user_id = a.user_id AND b.blocked_id = f.follower_id) \
           AND NOT EXISTS (SELECT 1 FROM notification_preferences s WHERE s.user_id = f.follower_id \
             AND s.topic = $3 AND s.channel = $4 AND NOT s.enabled)"
    )))
    .bind(id)
    .bind(NotificationKind::NewList)
    .bind(NotificationTopic::NewList)
    .bind(NotificationChannel::Bell)
    .execute(db)
    .await?;
    Ok(())
}

// ----- finding and liking ----------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct ListSearch<'a> {
    pub name: Option<&'a str>,
    /// Only lists that have it.
    pub work: Option<Uuid>,
    pub owner: Option<Uuid>,
}

const MATCHES: &str = "($1::text IS NULL OR l.search_text LIKE '%' || $1 || '%') \
    AND ($2::uuid IS NULL OR EXISTS (SELECT 1 FROM reading_list_works x WHERE x.list_id = l.id AND x.work_id = $2)) \
    AND ($3::uuid IS NULL OR l.user_id = $3)";

/// `fold_words` leaves no LIKE wildcards.
fn name_of(q: &ListSearch<'_>) -> Option<String> {
    q.name.map(fold_words).filter(|n| !n.is_empty())
}

/// Public lists with something to read, the latest published first.
pub async fn recent<'e>(
    db: impl PgExecutor<'e>,
    q: &ListSearch<'_>,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<ReadingList>> {
    let readable = readable();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed FROM reading_lists l \
         WHERE {LISTED} AND l.published_at IS NOT NULL AND {readable} AND {MATCHES} \
           AND ($4::timestamptz IS NULL OR (l.published_at, l.id) < ($4, $5)) \
         ORDER BY l.published_at DESC, l.id DESC LIMIT $6"
    )))
    .bind(name_of(q))
    .bind(q.work)
    .bind(q.owner)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await
}

/// The same lists, the most liked first.
pub async fn most_liked<'e>(
    db: impl PgExecutor<'e>,
    q: &ListSearch<'_>,
    after: Option<(i32, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<ReadingList>> {
    let readable = readable();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed FROM reading_lists l \
         WHERE {LISTED} AND l.published_at IS NOT NULL AND {readable} AND {MATCHES} \
           AND ($4::int IS NULL OR (l.like_count, l.id) < ($4, $5)) \
         ORDER BY l.like_count DESC, l.id DESC LIMIT $6"
    )))
    .bind(name_of(q))
    .bind(q.work)
    .bind(q.owner)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count_public<'e>(db: impl PgExecutor<'e>, q: &ListSearch<'_>) -> sqlx::Result<i64> {
    let readable = readable();
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM reading_lists l \
         WHERE {LISTED} AND l.published_at IS NOT NULL AND {readable} AND {MATCHES}"
    )))
    .bind(name_of(q))
    .bind(q.work)
    .bind(q.owner)
    .fetch_one(db)
    .await
}

/// The list must be locked, so the count stays right.
pub async fn set_liked(
    conn: &mut PgConnection,
    id: Uuid,
    user: Uuid,
    liked: bool,
) -> sqlx::Result<()> {
    let sql = if liked {
        "INSERT INTO list_likes (list_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM list_likes WHERE list_id = $1 AND user_id = $2"
    };
    sqlx::query(sql)
        .bind(id)
        .bind(user)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "UPDATE reading_lists SET like_count = (SELECT count(*) FROM list_likes WHERE list_id = $1) \
         WHERE id = $1",
    )
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn is_liked<'e>(db: impl PgExecutor<'e>, id: Uuid, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM list_likes WHERE list_id = $1 AND user_id = $2)",
    )
    .bind(id)
    .bind(user)
    .fetch_one(db)
    .await
}

/// Lists the user liked that are still public, the latest liked first.
pub async fn liked_by<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<(Timestamp, ReadingList)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        liked_at: Timestamp,
        #[sqlx(flatten)]
        list: ReadingList,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT k.created_at AS liked_at, {COLUMNS}, {LISTED} AS listed \
         FROM list_likes k JOIN reading_lists l ON l.id = k.list_id \
         WHERE k.user_id = $1 AND {LISTED} \
           AND ($2::timestamptz IS NULL OR (k.created_at, k.list_id) < ($2, $3)) \
         ORDER BY k.created_at DESC, k.list_id DESC LIMIT $4"
    )))
    .bind(user)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.liked_at, r.list)).collect())
}

pub async fn count_liked_by<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM list_likes k JOIN reading_lists l ON l.id = k.list_id \
         WHERE k.user_id = $1 AND {LISTED}"
    )))
    .bind(user)
    .fetch_one(db)
    .await
}

pub async fn set_comments<'e>(db: impl PgExecutor<'e>, id: Uuid, on: bool) -> sqlx::Result<()> {
    sqlx::query("UPDATE reading_lists SET comments_enabled = $2 WHERE id = $1")
        .bind(id)
        .bind(on)
        .execute(db)
        .await?;
    Ok(())
}

// ----- lists edited by a group ------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Member {
    pub id: Uuid,
    pub list_id: Uuid,
    pub user_id: Uuid,
    pub name: String,
}

const MEMBER: &str =
    "SELECT m.id, m.list_id, m.user_id, u.display_name AS name FROM list_members m \
    JOIN users u ON u.id = m.user_id AND u.deleted_at IS NULL";

/// In the order they came.
pub async fn members<'e>(db: impl PgExecutor<'e>, list: Uuid) -> sqlx::Result<Vec<Member>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "{MEMBER} WHERE m.list_id = $1 ORDER BY m.joined_at, m.id"
    )))
    .bind(list)
    .fetch_all(db)
    .await
}

pub async fn member<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Member>> {
    sqlx::query_as(AssertSqlSafe(format!("{MEMBER} WHERE m.id = $1")))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn is_member<'e>(db: impl PgExecutor<'e>, list: Uuid, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM list_members WHERE list_id = $1 AND user_id = $2)",
    )
    .bind(list)
    .bind(user)
    .fetch_one(db)
    .await
}

/// The list must be locked, so the limit holds.
pub async fn add_member<'e>(db: impl PgExecutor<'e>, list: Uuid, user: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO list_members (list_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(list)
    .bind(user)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_member<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM list_members WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Lists of others the user helps with, the most recently changed first.
pub async fn shared_with<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
) -> sqlx::Result<Vec<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed FROM reading_lists l JOIN list_members m ON m.list_id = l.id \
         WHERE m.user_id = $1 AND l.hidden_at IS NULL ORDER BY l.updated_at DESC, l.id"
    )))
    .bind(user)
    .fetch_all(db)
    .await
}

pub async fn set_invite<'e>(
    db: impl PgExecutor<'e>,
    list: Uuid,
    token_hash: &[u8],
    expires_at: Timestamp,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO list_invites (list_id, token_hash, expires_at) VALUES ($1, $2, $3) \
         ON CONFLICT (list_id) DO UPDATE SET token_hash = $2, expires_at = $3, created_at = now()",
    )
    .bind(list)
    .bind(token_hash)
    .bind(expires_at)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn cancel_invite<'e>(db: impl PgExecutor<'e>, list: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM list_invites WHERE list_id = $1")
        .bind(list)
        .execute(db)
        .await?;
    Ok(())
}

/// When the link of the list stops working, while there is one.
pub async fn invite_expiry<'e>(
    db: impl PgExecutor<'e>,
    list: Uuid,
) -> sqlx::Result<Option<Timestamp>> {
    sqlx::query_scalar(
        "SELECT expires_at FROM list_invites WHERE list_id = $1 AND expires_at > now()",
    )
    .bind(list)
    .fetch_optional(db)
    .await
}

/// The list a valid link is for, unless a moderator hid it.
pub async fn invited_to<'e>(
    db: impl PgExecutor<'e>,
    token_hash: &[u8],
) -> sqlx::Result<Option<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {LISTED} AS listed FROM reading_lists l JOIN list_invites i ON i.list_id = l.id \
         WHERE i.token_hash = $1 AND i.expires_at > now() AND l.hidden_at IS NULL \
           AND EXISTS (SELECT 1 FROM users o WHERE o.id = l.user_id AND o.status = 'active' AND o.deleted_at IS NULL)"
    )))
    .bind(token_hash)
    .fetch_optional(db)
    .await
}
