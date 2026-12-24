//! Groups that translate, and the credits of chapters.

use std::collections::HashMap;

use domain::{
    content::Chapter,
    group::{
        ChapterReview, GroupDraft, GroupReason, GroupRequest, GroupRole, GroupStatus, ScanGroup,
        Seat, SuggestionStatus, WorkSuggestion,
    },
    notification::NotificationKind,
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

use super::{
    content::CHAPTER_COLUMNS,
    library::{VISIBLE_CHAPTER, VISIBLE_WORK},
};

pub const GROUP_COLUMNS: &str = "g.id, g.slug, g.name, g.description, g.links, g.donation_url, \
    g.status, g.status_note, g.logo_media_id, g.trusted, g.max_bytes, g.max_chapters_day, g.created_at, g.updated_at";

/// By name; keyset on `(lower(name), id)`. Without a status, the ones readers see.
pub async fn list<'e>(
    db: impl PgExecutor<'e>,
    search: &str,
    statuses: &[&str],
    followed_by: Option<Uuid>,
    after: Option<(String, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<ScanGroup>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {GROUP_COLUMNS} FROM scan_groups g WHERE g.status = ANY($1) \
           AND search_fold(g.name) LIKE '%' || search_fold($2) || '%' \
           AND ($3::text IS NULL OR (lower(g.name), g.id) > ($3, $4)) \
           AND ($6::uuid IS NULL OR EXISTS (SELECT 1 FROM group_follows f WHERE f.group_id = g.id AND f.user_id = $6)) \
         ORDER BY lower(g.name), g.id LIMIT $5"
    )))
    .bind(statuses)
    .bind(search)
    .bind(after.as_ref().map(|a| a.0.clone()))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .bind(followed_by)
    .fetch_all(db)
    .await
}

pub async fn count<'e>(
    db: impl PgExecutor<'e>,
    search: &str,
    statuses: &[&str],
    followed_by: Option<Uuid>,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM scan_groups g WHERE g.status = ANY($1) \
           AND search_fold(g.name) LIKE '%' || search_fold($2) || '%' \
           AND ($3::uuid IS NULL OR EXISTS (SELECT 1 FROM group_follows f WHERE f.group_id = g.id AND f.user_id = $3))",
    )
    .bind(statuses)
    .bind(search)
    .bind(followed_by)
    .fetch_one(db)
    .await
}

pub async fn find<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<ScanGroup>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {GROUP_COLUMNS} FROM scan_groups g WHERE g.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn find_by_slug<'e>(
    db: impl PgExecutor<'e>,
    slug: &str,
) -> sqlx::Result<Option<ScanGroup>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {GROUP_COLUMNS} FROM scan_groups g WHERE g.slug = $1"
    )))
    .bind(slug)
    .fetch_optional(db)
    .await
}

/// Loads a group and locks its row until the transaction ends.
pub async fn lock(db: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<ScanGroup>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {GROUP_COLUMNS} FROM scan_groups g WHERE g.id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn upsert<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    d: &GroupDraft,
    by: Option<Uuid>,
) -> sqlx::Result<ScanGroup> {
    sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO scan_groups AS g (id, slug, name, description, links, donation_url, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (id) DO UPDATE SET slug = EXCLUDED.slug, name = EXCLUDED.name, \
           description = EXCLUDED.description, links = EXCLUDED.links, \
           donation_url = EXCLUDED.donation_url, updated_at = now() \
         RETURNING {GROUP_COLUMNS}"
    )))
    .bind(id)
    .bind(&d.slug)
    .bind(&d.name)
    .bind(&d.description)
    .bind(sqlx::types::Json(&d.links))
    .bind(&d.donation_url)
    .bind(by)
    .fetch_one(db)
    .await
}

pub async fn set_status<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    status: GroupStatus,
    note: &str,
) -> sqlx::Result<ScanGroup> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE scan_groups g SET status = $2, status_note = $3, updated_at = now() \
         WHERE g.id = $1 RETURNING {GROUP_COLUMNS}"
    )))
    .bind(id)
    .bind(status)
    .bind(note)
    .fetch_one(db)
    .await
}

pub async fn set_logo<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    media: Option<Uuid>,
) -> sqlx::Result<ScanGroup> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE scan_groups g SET logo_media_id = $2, updated_at = now() \
         WHERE g.id = $1 RETURNING {GROUP_COLUMNS}"
    )))
    .bind(id)
    .bind(media)
    .fetch_one(db)
    .await
}

// ----- credits ---------------------------------------------------------------

/// The groups of each chapter, in the order they were credited.
pub async fn of_chapters<'e>(
    db: impl PgExecutor<'e>,
    chapters: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Vec<ScanGroup>>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        chapter_id: Uuid,
        #[sqlx(flatten)]
        group: ScanGroup,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT cg.chapter_id, {GROUP_COLUMNS} FROM chapter_groups cg \
         JOIN scan_groups g ON g.id = cg.group_id WHERE cg.chapter_id = ANY($1) \
         ORDER BY cg.chapter_id, cg.position, g.id"
    )))
    .bind(chapters)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<ScanGroup>> = HashMap::new();
    for r in rows {
        out.entry(r.chapter_id).or_default().push(r.group);
    }
    Ok(out)
}

/// The groups readers see in the chapters of each work, by how much they did.
pub async fn of_works<'e>(
    db: impl PgExecutor<'e>,
    works: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Vec<ScanGroup>>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        work_id: Uuid,
        #[sqlx(flatten)]
        group: ScanGroup,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT t.work_id, {GROUP_COLUMNS} FROM ( \
           SELECT c.work_id, cg.group_id, count(*) AS n FROM chapters c \
           JOIN chapter_groups cg ON cg.chapter_id = c.id \
           WHERE c.work_id = ANY($1) AND {VISIBLE_CHAPTER} GROUP BY 1, 2) t \
         JOIN scan_groups g ON g.id = t.group_id WHERE g.status <> 'suspended' \
         ORDER BY t.work_id, t.n DESC, lower(g.name)"
    )))
    .bind(works)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<ScanGroup>> = HashMap::new();
    for r in rows {
        out.entry(r.work_id).or_default().push(r.group);
    }
    Ok(out)
}

/// Replaces who is credited in these chapters. Returns how many there were.
pub async fn credit(
    db: &mut PgConnection,
    chapters: &[Uuid],
    groups: &[Uuid],
) -> sqlx::Result<u64> {
    let found: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM chapters WHERE id = ANY($1) ORDER BY id FOR UPDATE")
            .bind(chapters)
            .fetch_all(&mut *db)
            .await?;
    sqlx::query("DELETE FROM chapter_groups WHERE chapter_id = ANY($1) AND group_id <> ALL($2)")
        .bind(&found)
        .bind(groups)
        .execute(&mut *db)
        .await?;
    sqlx::query(
        "INSERT INTO chapter_groups (chapter_id, group_id, position) \
         SELECT c.id, t.id, t.o FROM unnest($1::uuid[]) c(id) \
         CROSS JOIN unnest($2::uuid[]) WITH ORDINALITY AS t(id, o) \
         ON CONFLICT (chapter_id, group_id) DO UPDATE SET position = EXCLUDED.position",
    )
    .bind(&found)
    .bind(groups)
    .execute(&mut *db)
    .await?;
    Ok(found.len() as u64)
}

/// `(works, chapters)` readers see of each group.
pub async fn totals<'e>(
    db: impl PgExecutor<'e>,
    groups: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, (i64, i64)>> {
    let rows: Vec<(Uuid, i64, i64)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT cg.group_id, count(DISTINCT c.work_id), count(*) FROM chapter_groups cg \
         JOIN chapters c ON c.id = cg.chapter_id JOIN works w ON w.id = c.work_id \
         WHERE cg.group_id = ANY($1) AND {VISIBLE_WORK} AND {VISIBLE_CHAPTER} GROUP BY 1"
    )))
    .bind(groups)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(id, w, c)| (id, (w, c))).collect())
}

/// What readers see of a group, the latest first; keyset on `(published_at, id)`.
pub async fn chapters<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Chapter>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {CHAPTER_COLUMNS} FROM chapters c JOIN works w ON w.id = c.work_id \
         WHERE EXISTS (SELECT 1 FROM chapter_groups cg WHERE cg.chapter_id = c.id AND cg.group_id = $1) \
           AND {VISIBLE_WORK} AND {VISIBLE_CHAPTER} \
           AND ($2::timestamptz IS NULL OR (c.published_at, c.id) < ($2, $3)) \
         ORDER BY c.published_at DESC, c.id DESC LIMIT $4"
    )))
    .bind(group)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

// ----- people ----------------------------------------------------------------

/// The person works in the group `m` now; a leader only with the second step on.
const READY: &str = "(m.role = 'member' OR EXISTS (SELECT 1 FROM two_factor t \
    WHERE t.user_id = m.user_id AND t.enabled_at IS NOT NULL))";

/// Where the person can work right now, and in which works.
pub async fn seats<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Vec<Seat>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT m.group_id, m.role, ARRAY(SELECT gw.work_id FROM group_works gw \
           JOIN works w ON w.id = gw.work_id AND w.deleted_at IS NULL WHERE gw.group_id = m.group_id) AS works \
         FROM group_members m JOIN scan_groups g ON g.id = m.group_id AND g.status = 'active' \
         WHERE m.user_id = $1 AND m.joined_at IS NOT NULL AND {READY}"
    )))
    .bind(user)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Membership {
    #[sqlx(flatten)]
    pub group: ScanGroup,
    pub role: GroupRole,
    /// `None`: invited.
    pub joined_at: Option<Timestamp>,
    pub shown: bool,
    /// Leads an active group and hasn't turned the second step on.
    pub needs_two_factor: bool,
}

/// Every group of the person, with the invitations to answer.
pub async fn memberships<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Vec<Membership>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {GROUP_COLUMNS}, m.role, m.joined_at, m.shown, \
           (g.status = 'active' AND m.joined_at IS NOT NULL AND NOT {READY}) AS needs_two_factor \
         FROM group_members m JOIN scan_groups g ON g.id = m.group_id \
         WHERE m.user_id = $1 AND (g.status = 'active' OR m.joined_at IS NOT NULL) ORDER BY lower(g.name)"
    )))
    .bind(user)
    .fetch_all(db)
    .await
}

pub async fn leads_any<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM group_members m JOIN scan_groups g ON g.id = m.group_id \
         WHERE m.user_id = $1 AND m.role = 'leader' AND m.joined_at IS NOT NULL AND g.status = 'active')",
    )
    .bind(user)
    .fetch_one(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Member {
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub role: GroupRole,
    pub joined_at: Option<Timestamp>,
    pub shown: bool,
    /// Has the second step of the sign-in on.
    pub two_factor: bool,
}

const MEMBER: &str = "SELECT m.user_id, u.username, u.display_name, m.role, m.joined_at, m.shown, \
    EXISTS (SELECT 1 FROM two_factor t WHERE t.user_id = u.id AND t.enabled_at IS NOT NULL) AS two_factor \
    FROM group_members m JOIN users u ON u.id = m.user_id AND u.deleted_at IS NULL";

/// Leaders first, then who joined first; the invited ones last.
pub async fn members<'e>(db: impl PgExecutor<'e>, group: Uuid) -> sqlx::Result<Vec<Member>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "{MEMBER} WHERE m.group_id = $1 ORDER BY m.joined_at IS NULL, m.role <> 'leader', m.joined_at, u.username"
    )))
    .bind(group)
    .fetch_all(db)
    .await
}

pub async fn member<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    user: Uuid,
) -> sqlx::Result<Option<Member>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "{MEMBER} WHERE m.group_id = $1 AND m.user_id = $2"
    )))
    .bind(group)
    .bind(user)
    .fetch_optional(db)
    .await
}

/// The account with this name, unless it blocked who invites.
pub async fn invitable<'e>(
    db: impl PgExecutor<'e>,
    username: &str,
    by: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT u.id FROM users u WHERE lower(u.username) = lower($1) AND u.status = 'active' AND u.deleted_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM user_blocks b WHERE b.user_id = u.id AND b.blocked_id = $2)",
    )
    .bind(username)
    .bind(by)
    .fetch_optional(db)
    .await
}

/// False when the person is already in the group, or invited.
pub async fn invite<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    user: Uuid,
    role: GroupRole,
    by: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query(
        "INSERT INTO group_members (group_id, user_id, role, invited_by) VALUES ($1, $2, $3, $4) \
         ON CONFLICT DO NOTHING",
    )
    .bind(group)
    .bind(user)
    .bind(role)
    .bind(by)
    .execute(db)
    .await
    .map(|r| r.rows_affected() > 0)
}

/// Accepts the invitation. False without one.
pub async fn join<'e>(db: impl PgExecutor<'e>, group: Uuid, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE group_members SET joined_at = now() \
         WHERE group_id = $1 AND user_id = $2 AND joined_at IS NULL",
    )
    .bind(group)
    .bind(user)
    .execute(db)
    .await
    .map(|r| r.rows_affected() > 0)
}

/// Also how an invitation is refused or cancelled; its notice goes with it.
pub async fn remove_member(conn: &mut PgConnection, group: Uuid, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query(
        "DELETE FROM group_notices WHERE group_id = $1 AND user_id = $2 AND kind = 'group_invite'",
    )
    .bind(group)
    .bind(user)
    .execute(&mut *conn)
    .await?;
    sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND user_id = $2")
        .bind(group)
        .bind(user)
        .execute(conn)
        .await
        .map(|r| r.rows_affected() > 0)
}

pub async fn set_role<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    user: Uuid,
    role: GroupRole,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE group_members SET role = $3 WHERE group_id = $1 AND user_id = $2")
        .bind(group)
        .bind(user)
        .bind(role)
        .execute(db)
        .await
        .map(|_| ())
}

pub async fn set_shown<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    user: Uuid,
    shown: bool,
) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE group_members SET shown = $3 \
         WHERE group_id = $1 AND user_id = $2 AND joined_at IS NOT NULL",
    )
    .bind(group)
    .bind(user)
    .bind(shown)
    .execute(db)
    .await
    .map(|r| r.rows_affected() > 0)
}

pub async fn notify<'e>(
    db: impl PgExecutor<'e>,
    users: &[Uuid],
    group: Option<Uuid>,
    kind: NotificationKind,
    subject: &str,
    note: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO group_notices (user_id, group_id, kind, subject, note) \
         SELECT u, $2, $3, $4, $5 FROM unnest($1::uuid[]) u",
    )
    .bind(users)
    .bind(group)
    .bind(kind)
    .bind(subject)
    .bind(note)
    .execute(db)
    .await
    .map(|_| ())
}

// ----- works -----------------------------------------------------------------

/// Works the group translates, by title.
pub async fn work_ids<'e>(db: impl PgExecutor<'e>, group: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT w.id FROM group_works gw JOIN works w ON w.id = gw.work_id AND w.deleted_at IS NULL \
         WHERE gw.group_id = $1 ORDER BY lower(w.title), w.id",
    )
    .bind(group)
    .fetch_all(db)
    .await
}

/// An active group that translates the work, which is not off the air for
/// copyright.
pub async fn may_translate<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    work: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM group_works gw JOIN scan_groups g ON g.id = gw.group_id \
           JOIN works w ON w.id = gw.work_id \
         WHERE gw.group_id = $1 AND gw.work_id = $2 AND g.status = 'active' AND NOT w.taken_down)",
    )
    .bind(group)
    .bind(work)
    .fetch_one(db)
    .await
}

/// Returns how many changed.
pub async fn assign_works<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    works: &[Uuid],
    by: Option<Uuid>,
) -> sqlx::Result<u64> {
    sqlx::query(
        "INSERT INTO group_works (group_id, work_id, assigned_by) \
         SELECT $1, w.id, $3 FROM works w WHERE w.id = ANY($2) AND w.deleted_at IS NULL ON CONFLICT DO NOTHING",
    )
    .bind(group)
    .bind(works)
    .bind(by)
    .execute(db)
    .await
    .map(|r| r.rows_affected())
}

pub async fn unassign_works<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    works: &[Uuid],
) -> sqlx::Result<u64> {
    sqlx::query("DELETE FROM group_works WHERE group_id = $1 AND work_id = ANY($2)")
        .bind(group)
        .bind(works)
        .execute(db)
        .await
        .map(|r| r.rows_affected())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Reach {
    pub group_id: Uuid,
    /// The chapter or its work is off the air for copyright.
    pub taken_down: bool,
    pub trusted: bool,
    /// Waits for a review.
    pub waiting: bool,
}

/// Which of these groups takes care of the chapter: credited for it, and
/// still translating its work.
pub async fn reach<'e>(
    db: impl PgExecutor<'e>,
    groups: &[Uuid],
    chapter: Uuid,
) -> sqlx::Result<Option<Reach>> {
    sqlx::query_as(
        "SELECT cg.group_id, (c.taken_down OR w.taken_down) AS taken_down, g.trusted, \
           EXISTS (SELECT 1 FROM chapter_reviews r WHERE r.chapter_id = c.id AND r.state = 'waiting') AS waiting \
         FROM chapter_groups cg \
         JOIN chapters c ON c.id = cg.chapter_id JOIN works w ON w.id = c.work_id AND w.deleted_at IS NULL \
         JOIN group_works gw ON gw.group_id = cg.group_id AND gw.work_id = c.work_id \
         JOIN scan_groups g ON g.id = cg.group_id AND g.status = 'active' \
         WHERE cg.chapter_id = $2 AND cg.group_id = ANY($1) ORDER BY cg.position LIMIT 1",
    )
    .bind(groups)
    .bind(chapter)
    .fetch_optional(db)
    .await
}

// ----- limits ----------------------------------------------------------------

pub async fn set_limits<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    trusted: bool,
    max_bytes: i64,
    max_chapters_day: i32,
) -> sqlx::Result<ScanGroup> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE scan_groups g SET trusted = $2, max_bytes = $3, max_chapters_day = $4, updated_at = now() \
         WHERE g.id = $1 RETURNING {GROUP_COLUMNS}"
    )))
    .bind(id)
    .bind(trusted)
    .bind(max_bytes)
    .bind(max_chapters_day)
    .fetch_one(db)
    .await
}

/// `(bytes, chapters created in the last 24 hours)`. A removed file counts
/// until it is really gone.
pub async fn usage<'e>(db: impl PgExecutor<'e>, group: Uuid) -> sqlx::Result<(i64, i64)> {
    sqlx::query_as(
        "SELECT (SELECT COALESCE(sum(byte_size), 0)::bigint FROM media WHERE group_id = $1), \
           (SELECT count(*) FROM chapter_groups cg JOIN chapters c ON c.id = cg.chapter_id \
             WHERE cg.group_id = $1 AND c.created_at > now() - interval '1 day' AND EXISTS \
               (SELECT 1 FROM group_members m WHERE m.group_id = $1 AND m.user_id = c.created_by))",
    )
    .bind(group)
    .fetch_one(db)
    .await
}

/// A suspended group publishes nothing more by itself. Returns how many
/// schedules were cancelled.
pub async fn cancel_schedules<'e>(db: impl PgExecutor<'e>, group: Uuid) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE chapters c SET scheduled_at = NULL, updated_at = now() \
         WHERE c.scheduled_at IS NOT NULL AND c.deleted_at IS NULL AND EXISTS \
           (SELECT 1 FROM chapter_groups cg WHERE cg.chapter_id = c.id AND cg.group_id = $1)",
    )
    .bind(group)
    .execute(db)
    .await
    .map(|r| r.rows_affected())
}

// ----- reviews ---------------------------------------------------------------

const REVIEW_COLUMNS: &str = "r.chapter_id, r.group_id, r.state, r.note, r.publish_at, \
    r.submitted_by, r.submitted_at, r.decided_at";
/// Waits for the team of the site: from an active group, not in the trash.
const TO_REVIEW: &str =
    "FROM chapter_reviews r JOIN chapters c ON c.id = r.chapter_id AND c.deleted_at IS NULL \
    JOIN scan_groups g ON g.id = r.group_id AND g.status = 'active' \
    JOIN works w ON w.id = c.work_id AND w.deleted_at IS NULL WHERE r.state = 'waiting'";

pub async fn submit<'e>(
    db: impl PgExecutor<'e>,
    chapter: Uuid,
    group: Uuid,
    by: Uuid,
    publish_at: Option<Timestamp>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO chapter_reviews (chapter_id, group_id, submitted_by, publish_at) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (chapter_id) DO UPDATE SET group_id = $2, submitted_by = $3, publish_at = $4, \
           state = 'waiting', note = '', submitted_at = now(), decided_by = NULL, decided_at = NULL",
    )
    .bind(chapter)
    .bind(group)
    .bind(by)
    .bind(publish_at)
    .execute(db)
    .await
    .map(|_| ())
}

pub async fn forget_review<'e>(db: impl PgExecutor<'e>, chapter: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM chapter_reviews WHERE chapter_id = $1")
        .bind(chapter)
        .execute(db)
        .await
        .map(|_| ())
}

/// Decides what waits. `None` when nothing did.
pub async fn decide<'e>(
    db: impl PgExecutor<'e>,
    chapter: Uuid,
    approve: bool,
    note: &str,
    by: Option<Uuid>,
) -> sqlx::Result<Option<ChapterReview>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE chapter_reviews r SET state = CASE WHEN $2 THEN 'approved' ELSE 'returned' END, \
           note = $3, decided_by = $4, decided_at = now() \
         WHERE r.chapter_id = $1 AND r.state = 'waiting' RETURNING {REVIEW_COLUMNS}"
    )))
    .bind(chapter)
    .bind(approve)
    .bind(note)
    .bind(by)
    .fetch_optional(db)
    .await
}

pub async fn reviews_of<'e>(
    db: impl PgExecutor<'e>,
    chapters: &[Uuid],
) -> sqlx::Result<Vec<ChapterReview>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {REVIEW_COLUMNS} FROM chapter_reviews r WHERE r.chapter_id = ANY($1)"
    )))
    .bind(chapters)
    .fetch_all(db)
    .await
}

/// Oldest first; keyset on `(submitted_at, chapter_id)`.
pub async fn to_review<'e>(
    db: impl PgExecutor<'e>,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<ChapterReview>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {REVIEW_COLUMNS} {TO_REVIEW} \
           AND ($1::timestamptz IS NULL OR (r.submitted_at, r.chapter_id) > ($1, $2)) \
         ORDER BY r.submitted_at, r.chapter_id LIMIT $3"
    )))
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count_to_review<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) {TO_REVIEW}")))
        .fetch_one(db)
        .await
}

/// "Work · Capítulo 5", for notices and records.
pub async fn chapter_subject<'e>(db: impl PgExecutor<'e>, chapter: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar(
        "SELECT w.title || ' · Capítulo ' || replace(c.number::float8::text, '.', ',') \
         FROM chapters c JOIN works w ON w.id = c.work_id WHERE c.id = $1",
    )
    .bind(chapter)
    .fetch_one(db)
    .await
}

/// Records that the person declared there is authorization.
pub async fn declare<'e>(
    db: impl PgExecutor<'e>,
    chapter: Uuid,
    group: Uuid,
    user: Uuid,
    subject: &str,
    statement: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO chapter_declarations (chapter_id, group_id, user_id, group_name, subject, statement) \
         SELECT $1, g.id, $3, g.name, $4, $5 FROM scan_groups g WHERE g.id = $2",
    )
    .bind(chapter)
    .bind(group)
    .bind(user)
    .bind(subject)
    .bind(statement)
    .execute(db)
    .await
    .map(|_| ())
}

/// Who leads the group, and `also` if they are still in it.
pub async fn to_warn<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    also: Option<Uuid>,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT user_id FROM group_members WHERE group_id = $1 AND joined_at IS NOT NULL \
           AND (role = 'leader' OR user_id = $2)",
    )
    .bind(group)
    .bind(also)
    .fetch_all(db)
    .await
}

// ----- suggested works -------------------------------------------------------

const SUGGESTION_COLUMNS: &str = "s.id, s.group_id, s.title, s.link, s.note, s.status, s.answer, \
    s.work_id, s.created_at, s.decided_at";

/// `None` when the group already has `max` waiting for an answer.
pub async fn suggest<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    group: Uuid,
    by: Uuid,
    text: (&str, &str, &str),
    max: i64,
) -> sqlx::Result<Option<WorkSuggestion>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO work_suggestions AS s (id, group_id, suggested_by, title, link, note) \
         SELECT $1, $2, $3, $4, $5, $6 WHERE \
           (SELECT count(*) FROM work_suggestions WHERE group_id = $2 AND status = 'waiting') < $7 \
         RETURNING {SUGGESTION_COLUMNS}"
    )))
    .bind(id)
    .bind(group)
    .bind(by)
    .bind(text.0)
    .bind(text.1)
    .bind(text.2)
    .bind(max)
    .fetch_optional(db)
    .await
}

/// The latest of a group.
pub async fn suggestions_of<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
) -> sqlx::Result<Vec<WorkSuggestion>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {SUGGESTION_COLUMNS} FROM work_suggestions s WHERE s.group_id = $1 \
         ORDER BY s.created_at DESC LIMIT 50"
    )))
    .bind(group)
    .fetch_all(db)
    .await
}

/// Waiting for an answer, the oldest first.
pub async fn waiting_suggestions<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<WorkSuggestion>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {SUGGESTION_COLUMNS} FROM work_suggestions s \
         JOIN scan_groups g ON g.id = s.group_id AND g.status = 'active' \
         WHERE s.status = 'waiting' ORDER BY s.created_at LIMIT 100"
    )))
    .fetch_all(db)
    .await
}

pub async fn count_suggestions<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM work_suggestions s JOIN scan_groups g ON g.id = s.group_id \
           AND g.status = 'active' WHERE s.status = 'waiting'",
    )
    .fetch_one(db)
    .await
}

/// `(suggestion, who made it)`. `None` when it was already answered.
pub async fn answer_suggestion<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    status: SuggestionStatus,
    answer: &str,
    work: Option<Uuid>,
) -> sqlx::Result<Option<(WorkSuggestion, Option<Uuid>)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        #[sqlx(flatten)]
        s: WorkSuggestion,
        suggested_by: Option<Uuid>,
    }
    let row: Option<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE work_suggestions s SET status = $2, answer = $3, work_id = $4, decided_at = now() \
         WHERE s.id = $1 AND s.status = 'waiting' RETURNING {SUGGESTION_COLUMNS}, s.suggested_by"
    )))
    .bind(id)
    .bind(status)
    .bind(answer)
    .bind(work)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|r| (r.s, r.suggested_by)))
}

// ----- readers -----------------------------------------------------------------

pub async fn set_follow<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    user: Uuid,
    follow: bool,
) -> sqlx::Result<()> {
    sqlx::query(if follow {
        "INSERT INTO group_follows (group_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM group_follows WHERE group_id = $1 AND user_id = $2"
    })
    .bind(group)
    .bind(user)
    .execute(db)
    .await
    .map(|_| ())
}

/// `(how many follow it, the user does)`.
pub async fn followers<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    user: Option<Uuid>,
) -> sqlx::Result<(i64, bool)> {
    sqlx::query_as(
        "SELECT count(*), COALESCE(bool_or(user_id = $2), false) FROM group_follows WHERE group_id = $1",
    )
    .bind(group)
    .bind(user)
    .fetch_one(db)
    .await
}

/// Who chose to appear on its page, leaders first.
pub async fn shown_members<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
) -> sqlx::Result<Vec<(String, GroupRole)>> {
    sqlx::query_as(
        "SELECT u.display_name, m.role FROM group_members m JOIN users u ON u.id = m.user_id \
         WHERE m.group_id = $1 AND m.joined_at IS NOT NULL AND m.shown AND u.status = 'active' AND u.deleted_at IS NULL \
         ORDER BY m.role <> 'leader', lower(u.display_name)",
    )
    .bind(group)
    .fetch_all(db)
    .await
}

/// Reporting again replaces what the person said.
pub async fn report<'e>(
    db: impl PgExecutor<'e>,
    group: Uuid,
    user: Uuid,
    reason: GroupReason,
    details: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO group_reports (group_id, user_id, reason, details) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (group_id, user_id) DO UPDATE SET reason = $3, details = $4, created_at = now()",
    )
    .bind(group)
    .bind(user)
    .bind(reason)
    .bind(details)
    .execute(db)
    .await
    .map(|_| ())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GroupReport {
    pub group_id: Uuid,
    pub reason: GroupReason,
    pub details: String,
    pub created_at: Timestamp,
}

/// Never says who reported.
pub async fn reports<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<GroupReport>> {
    sqlx::query_as(
        "SELECT group_id, reason, details, created_at FROM group_reports ORDER BY created_at LIMIT 200",
    )
    .fetch_all(db)
    .await
}

pub async fn close_reports<'e>(db: impl PgExecutor<'e>, group: Uuid) -> sqlx::Result<u64> {
    sqlx::query("DELETE FROM group_reports WHERE group_id = $1")
        .bind(group)
        .execute(db)
        .await
        .map(|r| r.rows_affected())
}

// ----- asking for a group --------------------------------------------------------

pub async fn requests_open<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT group_requests FROM site_settings")
        .fetch_one(db)
        .await
}

/// Readers have a group to see.
pub async fn any_shown<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM scan_groups WHERE status <> 'suspended')")
        .fetch_one(db)
        .await
}

/// `false` when it was already so.
pub async fn open_requests<'e>(db: impl PgExecutor<'e>, open: bool) -> sqlx::Result<bool> {
    sqlx::query("UPDATE site_settings SET group_requests = $1 WHERE group_requests <> $1")
        .bind(open)
        .execute(db)
        .await
        .map(|r| r.rows_affected() > 0)
}

const REQUEST_COLUMNS: &str = "id, user_id, name, link, note, status, answer, created_at";

/// `None` when the person already waits for an answer.
pub async fn request<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    user: Uuid,
    text: (&str, &str, &str),
) -> sqlx::Result<Option<GroupRequest>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO group_requests (id, user_id, name, link, note) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT DO NOTHING RETURNING {REQUEST_COLUMNS}"
    )))
    .bind(id)
    .bind(user)
    .bind(text.0)
    .bind(text.1)
    .bind(text.2)
    .fetch_optional(db)
    .await
}

/// The latest of a person.
pub async fn latest_request<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
) -> sqlx::Result<Option<GroupRequest>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {REQUEST_COLUMNS} FROM group_requests WHERE user_id = $1 ORDER BY created_at DESC LIMIT 1"
    )))
    .bind(user)
    .fetch_optional(db)
    .await
}

pub async fn waiting_requests<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<GroupRequest>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {REQUEST_COLUMNS} FROM group_requests WHERE status = 'waiting' ORDER BY created_at LIMIT 100"
    )))
    .fetch_all(db)
    .await
}

/// `(requests, reported groups)` that wait.
pub async fn count_requests<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<(i64, i64)> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT (SELECT count(*) FROM group_requests WHERE status = 'waiting'), \
           (SELECT count(*) FROM scan_groups g WHERE EXISTS (SELECT 1 FROM group_reports r WHERE r.group_id = g.id) \
              OR (g.status = 'active' AND {REPEATED}))"
    )))
    .fetch_one(db)
    .await
}

/// `None` when it was already answered.
pub async fn answer_request<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    status: SuggestionStatus,
    answer: &str,
) -> sqlx::Result<Option<GroupRequest>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE group_requests SET status = $2, answer = $3, decided_at = now() \
         WHERE id = $1 AND status = 'waiting' RETURNING {REQUEST_COLUMNS}"
    )))
    .bind(id)
    .bind(status)
    .bind(answer)
    .fetch_optional(db)
    .await
}

pub async fn link_request<'e>(db: impl PgExecutor<'e>, id: Uuid, group: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE group_requests SET group_id = $2 WHERE id = $1")
        .bind(id)
        .bind(group)
        .execute(db)
        .await
        .map(|_| ())
}

// ----- takedowns -----------------------------------------------------------------

/// Two or more takedowns in a year, with one nobody looked at yet. For `g`.
const REPEATED: &str =
    "(SELECT count(*) >= 2 AND max(k.created_at) > COALESCE(g.strikes_seen_at, '-infinity') \
    FROM group_strikes k WHERE k.group_id = g.id AND k.created_at > now() - interval '1 year')";

/// Counts a takedown for every group that translated those chapters (the ones
/// readers saw), and takes them out of the review. Returns the groups.
pub async fn strike(
    conn: &mut PgConnection,
    claim: Uuid,
    chapters: &[Uuid],
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query("DELETE FROM chapter_reviews WHERE state = 'waiting' AND chapter_id = ANY($1)")
        .bind(chapters)
        .execute(&mut *conn)
        .await?;
    sqlx::query_scalar(
        "INSERT INTO group_strikes (group_id, claim_id) SELECT DISTINCT cg.group_id, $1::uuid FROM chapter_groups cg \
         JOIN chapters c ON c.id = cg.chapter_id AND c.published_at IS NOT NULL WHERE cg.chapter_id = ANY($2) \
         ON CONFLICT DO NOTHING RETURNING group_id",
    )
    .bind(claim)
    .bind(chapters)
    .fetch_all(conn)
    .await
}

/// The takedown was undone.
pub async fn forgive<'e>(db: impl PgExecutor<'e>, claim: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM group_strikes WHERE claim_id = $1")
        .bind(claim)
        .execute(db)
        .await
        .map(|_| ())
}

/// Takedowns of the last year.
pub async fn strikes<'e>(db: impl PgExecutor<'e>, group: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM group_strikes WHERE group_id = $1 AND created_at > now() - interval '1 year'",
    )
    .bind(group)
    .fetch_one(db)
    .await
}

/// Active groups to think about suspending.
pub async fn repeated<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<ScanGroup>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {GROUP_COLUMNS} FROM scan_groups g WHERE g.status = 'active' AND {REPEATED} ORDER BY lower(g.name)"
    )))
    .fetch_all(db)
    .await
}

pub async fn see_strikes<'e>(db: impl PgExecutor<'e>, group: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE scan_groups SET strikes_seen_at = now() WHERE id = $1")
        .bind(group)
        .execute(db)
        .await
        .map(|_| ())
}

/// The chapter with this number is off the air for copyright, or the work is:
/// it isn't sent again, whatever its language.
pub async fn number_taken_down<'e>(
    db: impl PgExecutor<'e>,
    work: Uuid,
    number: f64,
    except: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM works WHERE id = $1 AND taken_down) OR EXISTS \
           (SELECT 1 FROM chapters WHERE work_id = $1 AND number = $2 AND taken_down AND id <> $3)",
    )
    .bind(work)
    .bind(number)
    .bind(except)
    .fetch_one(db)
    .await
}
