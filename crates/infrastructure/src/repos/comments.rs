use std::collections::HashMap;

use domain::{
    comment::{Comment, CommentPlace, CommentReason},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgExecutor};
use uuid::Uuid;

const COLUMNS: &str =
    "c.id, c.work_id, c.chapter_id, c.list_id, c.parent_id, c.user_id, c.body, c.spoiler, \
    c.version, c.created_at, c.edited_at, c.hidden_at, c.deleted_at, c.queued_at, c.words";
const VISIBLE: &str = "c.hidden_at IS NULL AND c.deleted_at IS NULL";
/// Comments of what is in the trash, or of a list that is private again, wait
/// there with it.
const LIVE: &str = "(EXISTS (SELECT 1 FROM chapters ch JOIN works w ON w.id = ch.work_id \
    WHERE ch.id = c.chapter_id AND ch.deleted_at IS NULL AND w.deleted_at IS NULL) \
    OR EXISTS (SELECT 1 FROM reading_lists l WHERE l.id = c.list_id AND l.is_public))";

/// The column of the place and its id.
fn place(p: CommentPlace) -> (&'static str, Uuid) {
    match p {
        CommentPlace::Chapter(id) => ("c.chapter_id", id),
        CommentPlace::List(id) => ("c.list_id", id),
    }
}

pub struct NewComment<'a> {
    pub id: Uuid,
    pub place: CommentPlace,
    /// Of the chapter.
    pub work_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    pub user_id: Uuid,
    pub body: &'a str,
    pub spoiler: bool,
    /// Banned words found: any puts the comment in the queue.
    pub words: &'a [String],
}

pub async fn insert<'e>(db: impl PgExecutor<'e>, c: &NewComment<'_>) -> sqlx::Result<Comment> {
    let (chapter, list) = match c.place {
        CommentPlace::Chapter(id) => (Some(id), None),
        CommentPlace::List(id) => (None, Some(id)),
    };
    sqlx::query_as::<_, Comment>(AssertSqlSafe(format!(
        "INSERT INTO comments AS c (id, work_id, chapter_id, parent_id, user_id, body, spoiler, words, list_id, queued_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, CASE WHEN cardinality($8) > 0 THEN now() END) \
         RETURNING {COLUMNS}"
    )))
    .bind(c.id)
    .bind(c.work_id)
    .bind(chapter)
    .bind(c.parent_id)
    .bind(c.user_id)
    .bind(c.body)
    .bind(c.spoiler)
    .bind(c.words)
    .bind(list)
    .fetch_one(db)
    .await
}

pub async fn find<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Comment>> {
    sqlx::query_as::<_, Comment>(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM comments c WHERE c.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Locks the row until the end of the transaction.
pub async fn lock<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Comment>> {
    sqlx::query_as::<_, Comment>(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM comments c WHERE c.id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// New text. It enters the queue when it has banned words, and stays there
/// when someone reported it.
pub async fn edit<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    body: &str,
    spoiler: bool,
    words: &[String],
) -> sqlx::Result<Comment> {
    sqlx::query_as::<_, Comment>(AssertSqlSafe(format!(
        "UPDATE comments c SET body = $2, spoiler = $3, words = $4, version = version + 1, \
           edited_at = now(), queued_at = CASE WHEN cardinality($4) > 0 OR EXISTS \
             (SELECT 1 FROM comment_reports r WHERE r.comment_id = c.id AND r.closed_at IS NULL) \
             THEN COALESCE(queued_at, now()) END \
         WHERE c.id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(body)
    .bind(spoiler)
    .bind(words)
    .fetch_one(db)
    .await
}

/// Erases the text; the row stays only to hold its replies.
pub async fn delete<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE comments SET body = '', words = '{}', queued_at = NULL, deleted_at = now() \
         WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// Leaves the queue, optionally hidden or shown again.
pub async fn settle<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    hidden: bool,
    spoiler: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE comments SET queued_at = NULL, spoiler = $3, \
           hidden_at = CASE WHEN $2 THEN COALESCE(hidden_at, now()) END WHERE id = $1",
    )
    .bind(id)
    .bind(hidden)
    .bind(spoiler)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn enqueue<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE comments SET queued_at = COALESCE(queued_at, now()) WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// One report per person and comment; `false` when it was already there.
pub async fn add_report<'e>(
    db: impl PgExecutor<'e>,
    comment: Uuid,
    user: Uuid,
    reason: CommentReason,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "INSERT INTO comment_reports (comment_id, user_id, reason) VALUES ($1, $2, $3) \
         ON CONFLICT DO NOTHING",
    )
    .bind(comment)
    .bind(user)
    .bind(reason)
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn close_reports<'e>(db: impl PgExecutor<'e>, comment: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE comment_reports SET closed_at = now() WHERE comment_id = $1 AND closed_at IS NULL",
    )
    .bind(comment)
    .execute(db)
    .await?;
    Ok(())
}

/// Open reports of each comment, by reason.
pub async fn open_reports<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Vec<(CommentReason, i64)>>> {
    let rows: Vec<(Uuid, CommentReason, i64)> = sqlx::query_as(
        "SELECT comment_id, reason, count(*) FROM comment_reports \
         WHERE comment_id = ANY($1) AND closed_at IS NULL \
         GROUP BY comment_id, reason ORDER BY count(*) DESC, reason",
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

/// A comment as a reader sees it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CommentView {
    #[sqlx(flatten)]
    pub comment: Comment,
    /// `None` when the account was removed.
    pub author: Option<String>,
    pub reply_count: i64,
    /// The viewer reported it already.
    pub reported: bool,
    /// The viewer blocked its author.
    pub blocked: bool,
}

/// What each viewer finds in a conversation: visible comments, their own hidden
/// ones and removed ones that still hold replies.
fn shown() -> String {
    format!(
        "(({VISIBLE}) OR (c.deleted_at IS NULL AND c.user_id = $2) OR EXISTS \
          (SELECT 1 FROM comments a WHERE a.parent_id = c.id AND a.hidden_at IS NULL AND a.deleted_at IS NULL))"
    )
}

const VIEW: &str = "u.display_name AS author, \
    (SELECT count(*) FROM comments a WHERE a.parent_id = c.id AND a.hidden_at IS NULL AND a.deleted_at IS NULL) AS reply_count, \
    EXISTS (SELECT 1 FROM comment_reports r WHERE r.comment_id = c.id AND r.user_id = $2) AS reported, \
    EXISTS (SELECT 1 FROM user_blocks b WHERE b.user_id = $2 AND b.blocked_id = c.user_id) AS blocked";
const AUTHOR: &str = "LEFT JOIN users u ON u.id = c.user_id AND u.deleted_at IS NULL";

/// Comments of a chapter or list, the newest first.
pub async fn in_place<'e>(
    db: impl PgExecutor<'e>,
    at: CommentPlace,
    viewer: Option<Uuid>,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<CommentView>> {
    let shown = shown();
    let (column, id) = place(at);
    sqlx::query_as::<_, CommentView>(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {VIEW} FROM comments c {AUTHOR} \
         WHERE {column} = $1 AND c.parent_id IS NULL AND {shown} \
           AND ($3::timestamptz IS NULL OR (c.created_at, c.id) < ($3, $4)) \
         ORDER BY c.created_at DESC, c.id DESC LIMIT $5"
    )))
    .bind(id)
    .bind(viewer)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Answers to a comment, in the order of the conversation.
pub async fn replies<'e>(
    db: impl PgExecutor<'e>,
    parent: Uuid,
    viewer: Option<Uuid>,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<CommentView>> {
    let shown = shown();
    sqlx::query_as::<_, CommentView>(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {VIEW} FROM comments c {AUTHOR} \
         WHERE c.parent_id = $1 AND {shown} \
           AND ($3::timestamptz IS NULL OR (c.created_at, c.id) > ($3, $4)) \
         ORDER BY c.created_at, c.id LIMIT $5"
    )))
    .bind(parent)
    .bind(viewer)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn view<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    viewer: Option<Uuid>,
) -> sqlx::Result<CommentView> {
    sqlx::query_as::<_, CommentView>(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, {VIEW} FROM comments c {AUTHOR} WHERE c.id = $1"
    )))
    .bind(id)
    .bind(viewer)
    .fetch_one(db)
    .await
}

/// Visible comments of a chapter or list: `(threads, threads and replies)`.
pub async fn count<'e>(db: impl PgExecutor<'e>, at: CommentPlace) -> sqlx::Result<(i64, i64)> {
    let (column, id) = place(at);
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT count(*) FILTER (WHERE c.parent_id IS NULL), count(*) FROM comments c \
         WHERE {column} = $1 AND {VISIBLE}"
    )))
    .bind(id)
    .fetch_one(db)
    .await
}

// ----- moderation ------------------------------------------------------------

/// A comment with what a moderator needs to decide.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct QueuedComment {
    #[sqlx(flatten)]
    pub comment: Comment,
    pub display_name: Option<String>,
    pub username: Option<String>,
    pub suspended: bool,
    /// The work and the chapter, or the list.
    pub work_title: Option<String>,
    /// Comments are on in the work.
    pub work_enabled: Option<bool>,
    pub chapter_number: Option<f64>,
    pub chapter_title: Option<String>,
    pub list_title: Option<String>,
}

/// The queue, oldest first, or what is hidden, latest first.
pub async fn queue<'e>(
    db: impl PgExecutor<'e>,
    hidden: bool,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<QueuedComment>> {
    let (at, cmp, order) = if hidden {
        ("c.hidden_at", "<", "DESC")
    } else {
        ("c.queued_at", ">", "ASC")
    };
    sqlx::query_as::<_, QueuedComment>(AssertSqlSafe(format!(
        "SELECT {COLUMNS}, u.display_name, u.username, \
           EXISTS (SELECT 1 FROM comment_suspensions s WHERE s.user_id = c.user_id AND (s.until IS NULL OR s.until > now())) AS suspended, \
           w.title AS work_title, w.comments_enabled AS work_enabled, ch.number AS chapter_number, ch.title AS chapter_title, rl.title AS list_title \
         FROM comments c LEFT JOIN chapters ch ON ch.id = c.chapter_id LEFT JOIN works w ON w.id = c.work_id \
           LEFT JOIN reading_lists rl ON rl.id = c.list_id {AUTHOR} \
         WHERE {at} IS NOT NULL AND c.deleted_at IS NULL AND {LIVE} \
           AND ($1::timestamptz IS NULL OR ({at}, c.id) {cmp} ($1, $2)) \
         ORDER BY {at} {order}, c.id {order} LIMIT $3"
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
        "SELECT count(*) FROM comments c WHERE c.{at} IS NOT NULL AND c.deleted_at IS NULL AND {LIVE}"
    )))
    .fetch_one(db)
    .await
}

// ----- where comments are open -----------------------------------------------

pub async fn site_enabled<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT enabled FROM comment_settings")
        .fetch_one(db)
        .await
}

/// Returns whether it changed.
pub async fn set_site_enabled<'e>(db: impl PgExecutor<'e>, on: bool) -> sqlx::Result<bool> {
    let r = sqlx::query("UPDATE comment_settings SET enabled = $1 WHERE enabled <> $1")
        .bind(on)
        .execute(db)
        .await?;
    Ok(r.rows_affected() == 1)
}

/// `None`: no such work.
pub async fn work_enabled<'e>(db: impl PgExecutor<'e>, work: Uuid) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar("SELECT comments_enabled FROM works WHERE id = $1")
        .bind(work)
        .fetch_optional(db)
        .await
}

/// Works whose comments are off, by title: `(id, title)`.
pub async fn disabled_works<'e>(
    db: impl PgExecutor<'e>,
    limit: i64,
) -> sqlx::Result<Vec<(Uuid, String)>> {
    sqlx::query_as(
        "SELECT id, title FROM works WHERE NOT comments_enabled AND deleted_at IS NULL \
         ORDER BY lower(title), id LIMIT $1",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn set_work_enabled<'e>(
    db: impl PgExecutor<'e>,
    work: Uuid,
    on: bool,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE works SET comments_enabled = $2 WHERE id = $1 AND comments_enabled <> $2",
    )
    .bind(work)
    .bind(on)
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

// ----- banned words -----------------------------------------------------------

/// `(folded, as written)`, in alphabetical order.
pub async fn banned_words<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<(String, String)>> {
    sqlx::query_as("SELECT folded, word FROM banned_words ORDER BY folded")
        .fetch_all(db)
        .await
}

pub async fn add_banned_word<'e>(
    db: impl PgExecutor<'e>,
    folded: &str,
    word: &str,
    by: Option<Uuid>,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "INSERT INTO banned_words (folded, word, created_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(folded)
    .bind(word)
    .bind(by)
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn remove_banned_word<'e>(db: impl PgExecutor<'e>, folded: &str) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM banned_words WHERE folded = $1")
        .bind(folded)
        .execute(db)
        .await?;
    Ok(r.rows_affected() == 1)
}

// ----- suspensions --------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Suspension {
    pub user_id: Uuid,
    pub display_name: String,
    pub username: String,
    pub until: Option<Timestamp>,
    pub reason: String,
    pub created_at: Timestamp,
}

const SUSPENSION: &str =
    "SELECT s.user_id, u.display_name, u.username, s.until, s.reason, s.created_at \
    FROM comment_suspensions s JOIN users u ON u.id = s.user_id \
    WHERE (s.until IS NULL OR s.until > now())";

/// Who cannot comment now, the latest first.
pub async fn suspensions<'e>(db: impl PgExecutor<'e>, limit: i64) -> sqlx::Result<Vec<Suspension>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "{SUSPENSION} ORDER BY s.created_at DESC, s.user_id LIMIT $1"
    )))
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn suspension<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
) -> sqlx::Result<Option<Suspension>> {
    sqlx::query_as(AssertSqlSafe(format!("{SUSPENSION} AND s.user_id = $1")))
        .bind(user)
        .fetch_optional(db)
        .await
}

pub async fn suspend<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    until: Option<Timestamp>,
    reason: &str,
    by: Option<Uuid>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO comment_suspensions (user_id, until, reason, created_by) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (user_id) DO UPDATE SET until = $2, reason = $3, created_by = $4, created_at = now()",
    )
    .bind(user)
    .bind(until)
    .bind(reason)
    .bind(by)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn unsuspend<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM comment_suspensions WHERE user_id = $1")
        .bind(user)
        .execute(db)
        .await?;
    Ok(r.rows_affected() == 1)
}
