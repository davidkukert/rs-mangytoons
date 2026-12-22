//! Public pages of readers, who follows whom and who blocked whom.

use std::collections::HashMap;

use domain::{comment::CommentReason, profile::Profile, Timestamp};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

/// Anyone can open the page now; also needs the owner's account active.
pub(super) const OPEN: &str = "(p.is_public AND p.hidden_at IS NULL \
      AND (cardinality(p.words) = 0 OR p.approved_version IS NOT DISTINCT FROM p.version))";
const FROM: &str = "FROM profiles p JOIN users u ON u.id = p.user_id AND u.deleted_at IS NULL";

fn columns() -> String {
    format!(
        "p.id, p.user_id, u.display_name AS name, p.bio, p.is_public, p.show_lists, p.show_since, p.version, \
         p.words, p.approved_version, p.refused_at, p.hidden_at, p.queued_at, p.updated_at, u.created_at AS since, \
         (SELECT count(*) FROM follows f JOIN users x ON x.id = f.follower_id \
           WHERE f.user_id = p.user_id AND x.status = 'active' AND x.deleted_at IS NULL) AS follower_count, \
         ({OPEN} AND u.status = 'active') AS listed"
    )
}

pub async fn find<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Profile>> {
    let columns = columns();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {columns} {FROM} WHERE p.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn of_user<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Option<Profile>> {
    let columns = columns();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {columns} {FROM} WHERE p.user_id = $1"
    )))
    .bind(user)
    .fetch_optional(db)
    .await
}

/// Page of each account that has one open: `(account, page)`.
pub async fn open_of_users<'e>(
    db: impl PgExecutor<'e>,
    users: &[Uuid],
) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT p.user_id, p.id {FROM} WHERE p.user_id = ANY($1) AND {OPEN} AND u.status = 'active'"
    )))
    .bind(users)
    .fetch_all(db)
    .await
}

/// Changes to one page wait for each other.
pub async fn lock<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Profile>> {
    let columns = columns();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {columns} {FROM} WHERE p.id = $1 FOR UPDATE OF p"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn lock_of_user<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
) -> sqlx::Result<Option<Profile>> {
    let columns = columns();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {columns} {FROM} WHERE p.user_id = $1 FOR UPDATE OF p"
    )))
    .bind(user)
    .fetch_optional(db)
    .await
}

/// The page of the user, made private when there was none yet.
pub async fn ensure(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<Profile> {
    sqlx::query("INSERT INTO profiles (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user)
        .execute(&mut *conn)
        .await?;
    lock_of_user(conn, user)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub struct ProfileChange<'a> {
    pub is_public: bool,
    pub bio: &'a str,
    pub show_lists: bool,
    pub show_since: bool,
    pub words: &'a [String],
    /// The name or the bio changed.
    pub new_texts: bool,
}

pub async fn update<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    c: &ProfileChange<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE profiles SET is_public = $2, bio = $3, show_lists = $4, show_since = $5, words = $6, \
           version = version + CASE WHEN $7 THEN 1 ELSE 0 END, updated_at = now(), \
           refused_at = CASE WHEN $2 OR $7 THEN NULL ELSE refused_at END WHERE id = $1",
    )
    .bind(id)
    .bind(c.is_public)
    .bind(c.bio)
    .bind(c.show_lists)
    .bind(c.show_since)
    .bind(c.words)
    .bind(c.new_texts)
    .execute(db)
    .await?;
    Ok(())
}

// ----- moderation -------------------------------------------------------------------

/// Puts the page in the moderators' queue or takes it out, as it is now. Goes
/// after every change of its texts, visibility or reports.
pub async fn requeue<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE profiles p SET queued_at = CASE WHEN p.is_public AND p.hidden_at IS NULL AND ( \
             (cardinality(p.words) > 0 AND p.approved_version IS DISTINCT FROM p.version) \
             OR EXISTS (SELECT 1 FROM profile_reports r WHERE r.profile_id = p.id AND r.closed_at IS NULL)) \
           THEN COALESCE(p.queued_at, now()) END WHERE p.id = $1",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn approve<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE profiles SET approved_version = version, hidden_at = NULL WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn refuse<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE profiles SET is_public = false, refused_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn hide<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE profiles SET hidden_at = COALESCE(hidden_at, now()) WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// One report per person and version of the texts.
pub async fn add_report<'e>(
    db: impl PgExecutor<'e>,
    profile: &Profile,
    user: Uuid,
    reason: CommentReason,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO profile_reports AS r (profile_id, user_id, reason, version) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (profile_id, user_id) DO UPDATE \
           SET reason = $3, version = $4, created_at = now(), closed_at = NULL WHERE r.version <> $4",
    )
    .bind(profile.id)
    .bind(user)
    .bind(reason)
    .bind(profile.version)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn close_reports<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE profile_reports SET closed_at = now() WHERE profile_id = $1 AND closed_at IS NULL",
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
        "SELECT profile_id, reason, count(*) FROM profile_reports \
         WHERE profile_id = ANY($1) AND closed_at IS NULL \
         GROUP BY profile_id, reason ORDER BY count(*) DESC, reason",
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

/// A page with what a moderator needs to decide.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct QueuedProfile {
    #[sqlx(flatten)]
    pub profile: Profile,
    pub username: String,
    pub suspended: bool,
}

/// The queue, oldest first, or what is hidden, latest first.
pub async fn queue<'e>(
    db: impl PgExecutor<'e>,
    hidden: bool,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<QueuedProfile>> {
    let (at, cmp, order) = if hidden {
        ("p.hidden_at", "<", "DESC")
    } else {
        ("p.queued_at", ">", "ASC")
    };
    let columns = columns();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {columns}, u.username, \
           EXISTS (SELECT 1 FROM comment_suspensions s WHERE s.user_id = p.user_id AND (s.until IS NULL OR s.until > now())) AS suspended \
         {FROM} WHERE {at} IS NOT NULL AND ($1::timestamptz IS NULL OR ({at}, p.id) {cmp} ($1, $2)) \
         ORDER BY {at} {order}, p.id {order} LIMIT $3"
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
        "SELECT count(*) {FROM} WHERE p.{at} IS NOT NULL"
    )))
    .fetch_one(db)
    .await
}

// ----- following and blocking -----------------------------------------------------------

/// What there is between the viewer and a page's owner.
#[derive(Debug, Clone, Copy, Default, sqlx::FromRow)]
pub struct Relation {
    pub following: bool,
    /// The viewer blocked the owner.
    pub blocked: bool,
    /// The owner blocked the viewer.
    pub blocked_by: bool,
    /// The viewer reported the page as it is now.
    pub reported: bool,
}

pub async fn relation<'e>(
    db: impl PgExecutor<'e>,
    viewer: Uuid,
    profile: &Profile,
) -> sqlx::Result<Relation> {
    sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM follows WHERE follower_id = $1 AND user_id = $2) AS following, \
           EXISTS (SELECT 1 FROM user_blocks WHERE user_id = $1 AND blocked_id = $2) AS blocked, \
           EXISTS (SELECT 1 FROM user_blocks WHERE user_id = $2 AND blocked_id = $1) AS blocked_by, \
           EXISTS (SELECT 1 FROM profile_reports WHERE profile_id = $3 AND user_id = $1 AND version = $4) AS reported",
    )
    .bind(viewer)
    .bind(profile.user_id)
    .bind(profile.id)
    .bind(profile.version)
    .fetch_one(db)
    .await
}

pub async fn is_blocked<'e>(db: impl PgExecutor<'e>, by: Uuid, person: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM user_blocks WHERE user_id = $1 AND blocked_id = $2)",
    )
    .bind(by)
    .bind(person)
    .fetch_one(db)
    .await
}

/// Following and blocking between two people happen one at a time.
pub async fn lock_pair(conn: &mut PgConnection, a: Uuid, b: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('people:' || $1::text || $2::text, 0))",
    )
    .bind(a.min(b))
    .bind(a.max(b))
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn follow<'e>(db: impl PgExecutor<'e>, follower: Uuid, user: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO follows (follower_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(follower)
    .bind(user)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn unfollow<'e>(db: impl PgExecutor<'e>, follower: Uuid, user: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM follows WHERE follower_id = $1 AND user_id = $2")
        .bind(follower)
        .bind(user)
        .execute(db)
        .await?;
    Ok(())
}

/// Open pages of the people the user follows, the latest followed first.
pub async fn followed_by<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<(Timestamp, Profile)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        followed_at: Timestamp,
        #[sqlx(flatten)]
        profile: Profile,
    }
    let columns = columns();
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT k.created_at AS followed_at, {columns} {FROM} JOIN follows k ON k.user_id = p.user_id \
         WHERE k.follower_id = $1 AND {OPEN} AND u.status = 'active' \
           AND ($2::timestamptz IS NULL OR (k.created_at, p.id) < ($2, $3)) \
         ORDER BY k.created_at DESC, p.id DESC LIMIT $4"
    )))
    .bind(user)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.followed_at, r.profile))
        .collect())
}

pub async fn count_followed_by<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) {FROM} JOIN follows k ON k.user_id = p.user_id \
         WHERE k.follower_id = $1 AND {OPEN} AND u.status = 'active'"
    )))
    .bind(user)
    .fetch_one(db)
    .await
}

/// Nobody follows the other any more, and their notices leave. The pair must
/// be locked.
pub async fn block(conn: &mut PgConnection, user: Uuid, person: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO user_blocks (user_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(user)
    .bind(person)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "DELETE FROM follows WHERE (follower_id = $1 AND user_id = $2) OR (follower_id = $2 AND user_id = $1)",
    )
    .bind(user)
    .bind(person)
    .execute(&mut *conn)
    .await?;
    // nor edits lists of the other
    sqlx::query(
        "DELETE FROM list_members m USING reading_lists l WHERE l.id = m.list_id \
           AND ((l.user_id = $1 AND m.user_id = $2) OR (l.user_id = $2 AND m.user_id = $1))",
    )
    .bind(user)
    .bind(person)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn count_blocks<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM user_blocks WHERE user_id = $1")
        .bind(user)
        .fetch_one(db)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Block {
    pub id: Uuid,
    /// `None` when the account was removed.
    pub name: Option<String>,
    pub created_at: Timestamp,
}

/// Who the user blocked, the latest first.
pub async fn blocks<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Vec<Block>> {
    sqlx::query_as(
        "SELECT b.id, u.display_name AS name, b.created_at FROM user_blocks b \
         LEFT JOIN users u ON u.id = b.blocked_id AND u.deleted_at IS NULL \
         WHERE b.user_id = $1 ORDER BY b.created_at DESC, b.id DESC",
    )
    .bind(user)
    .fetch_all(db)
    .await
}

/// By the id of the block.
pub async fn unblock<'e>(db: impl PgExecutor<'e>, user: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM user_blocks WHERE user_id = $1 AND id = $2")
        .bind(user)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn unblock_person<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    person: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM user_blocks WHERE user_id = $1 AND blocked_id = $2")
        .bind(user)
        .bind(person)
        .execute(db)
        .await?;
    Ok(())
}
