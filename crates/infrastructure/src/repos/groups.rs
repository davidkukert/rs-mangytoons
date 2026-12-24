//! Groups that translate, and the credits of chapters.

use std::collections::HashMap;

use domain::{
    content::Chapter,
    group::{GroupDraft, GroupStatus, ScanGroup},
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
