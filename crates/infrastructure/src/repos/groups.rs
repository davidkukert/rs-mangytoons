//! Groups that translate, and the credits of chapters.

use std::collections::HashMap;

use domain::{
    content::Chapter,
    group::{GroupDraft, GroupRole, GroupStatus, ScanGroup, Seat},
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
    g.status, g.status_note, g.logo_media_id, g.created_at, g.updated_at";

/// By name; keyset on `(lower(name), id)`. Without a status, the ones readers see.
pub async fn list<'e>(
    db: impl PgExecutor<'e>,
    search: &str,
    statuses: &[&str],
    after: Option<(String, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<ScanGroup>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {GROUP_COLUMNS} FROM scan_groups g WHERE g.status = ANY($1) \
           AND search_fold(g.name) LIKE '%' || search_fold($2) || '%' \
           AND ($3::text IS NULL OR (lower(g.name), g.id) > ($3, $4)) \
         ORDER BY lower(g.name), g.id LIMIT $5"
    )))
    .bind(statuses)
    .bind(search)
    .bind(after.as_ref().map(|a| a.0.clone()))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count<'e>(
    db: impl PgExecutor<'e>,
    search: &str,
    statuses: &[&str],
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM scan_groups g WHERE g.status = ANY($1) \
           AND search_fold(g.name) LIKE '%' || search_fold($2) || '%'",
    )
    .bind(statuses)
    .bind(search)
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
    group: Uuid,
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
}

/// Which of these groups takes care of the chapter: credited for it, and
/// still translating its work.
pub async fn reach<'e>(
    db: impl PgExecutor<'e>,
    groups: &[Uuid],
    chapter: Uuid,
) -> sqlx::Result<Option<Reach>> {
    sqlx::query_as(
        "SELECT cg.group_id, (c.taken_down OR w.taken_down) AS taken_down FROM chapter_groups cg \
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
