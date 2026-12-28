//! Volumes, chapters, pages and media metadata.

use sqlx::AssertSqlSafe;
use std::collections::HashMap;

use domain::{
    content::{Chapter, ChapterStatus, Media, MediaKind, Page, Volume},
    Timestamp,
};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

const VOLUME_COLUMNS: &str =
    "v.id, v.work_id, v.number, v.title, v.created_at, v.updated_at, v.deleted_at";
/// With the sales off, no chapter is paid; turning them on again brings it back.
pub const CHAPTER_COLUMNS: &str = "c.id, c.work_id, c.volume_id, c.number, c.title, c.language, \
    c.position, c.publication_status, c.page_count, c.published_at, c.scheduled_at, \
    CASE WHEN (SELECT sales_enabled FROM billing_settings) THEN c.free_at END AS free_at, \
    (c.held AND (SELECT sales_enabled FROM billing_settings)) AS held, c.created_by, c.updated_by, \
    c.created_at, c.updated_at, c.deleted_at";
pub(crate) const MEDIA_COLUMNS: &str =
    "m.id, m.kind, m.storage_key, m.content_type, m.byte_size, m.width, \
    m.height, m.checksum_sha256, m.original_filename, m.created_by, m.created_at, m.deleted_at, \
    m.variants";

// ----- volumes ---------------------------------------------------------------

pub async fn volumes_of<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
    include_deleted: bool,
) -> sqlx::Result<Vec<Volume>> {
    sqlx::query_as::<_, Volume>(AssertSqlSafe(format!(
        "SELECT {VOLUME_COLUMNS} FROM volumes v WHERE v.work_id = $1 AND ($2 OR v.deleted_at IS NULL) ORDER BY v.number"
    )))
    .bind(work_id)
    .bind(include_deleted)
    .fetch_all(db)
    .await
}

pub async fn find_volume<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Volume>> {
    sqlx::query_as::<_, Volume>(AssertSqlSafe(format!(
        "SELECT {VOLUME_COLUMNS} FROM volumes v WHERE v.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn upsert_volume<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    work_id: Uuid,
    number: i32,
    title: &str,
) -> sqlx::Result<Volume> {
    sqlx::query_as::<_, Volume>(AssertSqlSafe(format!(
        "INSERT INTO volumes AS v (id, work_id, number, title) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (id) DO UPDATE SET number = EXCLUDED.number, title = EXCLUDED.title, updated_at = now() \
         RETURNING {VOLUME_COLUMNS}"
    )))
    .bind(id)
    .bind(work_id)
    .bind(number)
    .bind(title)
    .fetch_one(db)
    .await
}

pub async fn set_volume_deleted<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    deleted: bool,
) -> sqlx::Result<Volume> {
    sqlx::query_as::<_, Volume>(AssertSqlSafe(format!(
        "UPDATE volumes v SET deleted_at = CASE WHEN $2 THEN now() ELSE NULL END, updated_at = now() \
         WHERE v.id = $1 RETURNING {VOLUME_COLUMNS}"
    )))
    .bind(id)
    .bind(deleted)
    .fetch_one(db)
    .await
}

// ----- chapters --------------------------------------------------------------

/// Chapter visibility filter.
#[derive(Debug, Clone, Default)]
pub struct ChapterVisibility {
    pub include_unpublished: bool,
    pub include_deleted: bool,
    /// Everything credited to these groups too, whatever its state.
    pub groups: Vec<Uuid>,
}

fn visibility_sql(v: &ChapterVisibility) -> String {
    if !v.groups.is_empty() {
        let ids: Vec<String> = v.groups.iter().map(|g| format!("'{g}'")).collect();
        return format!(
            " AND ((c.deleted_at IS NULL AND c.publication_status = 'published') \
               OR EXISTS (SELECT 1 FROM chapter_groups cg WHERE cg.chapter_id = c.id \
                 AND cg.group_id = ANY(ARRAY[{}]::uuid[])))",
            ids.join(",")
        );
    }
    let mut s = String::new();
    if !v.include_deleted {
        s.push_str(" AND c.deleted_at IS NULL");
    }
    if !v.include_unpublished {
        s.push_str(" AND c.publication_status = 'published'");
    }
    s
}

/// Chapters of a work ordered by position (or reversed), keyset paginated
/// on `(position, id)`.
pub async fn chapters_of<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
    vis: &ChapterVisibility,
    descending: bool,
    after: Option<(i32, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Chapter>> {
    let (op, dir) = if descending {
        ("<", "DESC")
    } else {
        (">", "ASC")
    };
    let cursor = if after.is_some() {
        format!(" AND (c.position, c.id) {op} ($2, $3)")
    } else {
        String::new()
    };
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "SELECT {CHAPTER_COLUMNS} FROM chapters c WHERE c.work_id = $1{}{cursor} \
         ORDER BY c.position {dir}, c.id {dir} LIMIT $4",
        visibility_sql(vis)
    )))
    .bind(work_id)
    .bind(after.map(|a| a.0).unwrap_or(0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count_chapters<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
    vis: &ChapterVisibility,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM chapters c WHERE c.work_id = $1{}",
        visibility_sql(vis)
    )))
    .bind(work_id)
    .fetch_one(db)
    .await
}

/// Number of public chapters per work (batch).
pub async fn public_chapter_counts<'e>(
    db: impl PgExecutor<'e>,
    work_ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, i64>> {
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT work_id, count(*) FROM chapters WHERE work_id = ANY($1) AND deleted_at IS NULL \
         AND publication_status = 'published' GROUP BY work_id",
    )
    .bind(work_ids)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Latest public chapter (highest position) per work (batch).
pub async fn latest_public_chapters<'e>(
    db: impl PgExecutor<'e>,
    work_ids: &[Uuid],
) -> sqlx::Result<Vec<Chapter>> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "SELECT DISTINCT ON (c.work_id) {CHAPTER_COLUMNS} FROM chapters c \
         WHERE c.work_id = ANY($1) AND c.deleted_at IS NULL AND c.publication_status = 'published' \
         ORDER BY c.work_id, c.position DESC, c.id DESC"
    )))
    .bind(work_ids)
    .fetch_all(db)
    .await
}

pub async fn find_chapter<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Chapter>> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "SELECT {CHAPTER_COLUMNS} FROM chapters c WHERE c.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn find_chapters<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
) -> sqlx::Result<Vec<Chapter>> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "SELECT {CHAPTER_COLUMNS} FROM chapters c WHERE c.id = ANY($1)"
    )))
    .bind(ids)
    .fetch_all(db)
    .await
}

/// Loads a chapter and locks its row until the transaction ends.
pub async fn lock_chapter(conn: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Chapter>> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "SELECT {CHAPTER_COLUMNS} FROM chapters c WHERE c.id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(conn)
    .await
}

const DUE: &str =
    "c.scheduled_at <= now() AND c.deleted_at IS NULL AND c.publication_status = 'draft'";

/// Drafts whose scheduled time has come, oldest first.
pub async fn due_chapter_ids<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT c.id FROM chapters c WHERE {DUE} ORDER BY c.scheduled_at, c.position, c.id"
    )))
    .fetch_all(db)
    .await
}

/// Locks a chapter if it is still due; `None` when it no longer is or when
/// another instance is already publishing it.
pub async fn lock_due_chapter(conn: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Chapter>> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "SELECT {CHAPTER_COLUMNS} FROM chapters c WHERE c.id = $1 AND {DUE} FOR UPDATE SKIP LOCKED"
    )))
    .bind(id)
    .fetch_optional(conn)
    .await
}

/// Sets or clears the scheduled time. `actor` is `None` for the system.
pub async fn set_chapter_schedule<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    at: Option<Timestamp>,
    actor: Option<Uuid>,
) -> sqlx::Result<Chapter> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "UPDATE chapters c SET scheduled_at = $2, updated_by = COALESCE($3, c.updated_by), \
         updated_at = now() WHERE c.id = $1 RETURNING {CHAPTER_COLUMNS}"
    )))
    .bind(id)
    .bind(at)
    .bind(actor)
    .fetch_one(db)
    .await
}

/// Neighbour chapter in reading order among visible chapters.
pub async fn neighbour<'e>(
    db: impl PgExecutor<'e>,
    chapter: &Chapter,
    vis: &ChapterVisibility,
    next: bool,
) -> sqlx::Result<Option<Chapter>> {
    let (op, dir) = if next { (">", "ASC") } else { ("<", "DESC") };
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "SELECT {CHAPTER_COLUMNS} FROM chapters c WHERE c.work_id = $1{} \
         AND (c.position, c.id) {op} ($2, $3) ORDER BY c.position {dir}, c.id {dir} LIMIT 1",
        visibility_sql(vis)
    )))
    .bind(chapter.work_id)
    .bind(chapter.position)
    .bind(chapter.id)
    .fetch_optional(db)
    .await
}

pub struct ChapterFields<'a> {
    pub volume_id: Option<Uuid>,
    pub number: f64,
    pub title: &'a str,
    pub language: &'a str,
}

pub async fn insert_chapter(
    conn: &mut PgConnection,
    id: Uuid,
    work_id: Uuid,
    f: &ChapterFields<'_>,
    actor: Option<Uuid>,
) -> sqlx::Result<Chapter> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "INSERT INTO chapters AS c (id, work_id, volume_id, number, title, language, position, created_by, updated_by) \
         VALUES ($1, $2, $3, $4, $5, $6, \
           COALESCE((SELECT max(position) FROM chapters WHERE work_id = $2), 0) + 1, $7, $7) \
         RETURNING {CHAPTER_COLUMNS}"
    )))
    .bind(id)
    .bind(work_id)
    .bind(f.volume_id)
    .bind(f.number)
    .bind(f.title)
    .bind(f.language)
    .bind(actor)
    .fetch_one(conn)
    .await
}

pub async fn update_chapter<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    f: &ChapterFields<'_>,
    actor: Option<Uuid>,
) -> sqlx::Result<Chapter> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "UPDATE chapters c SET volume_id = $2, number = $3, title = $4, language = $5, updated_by = $6, \
         updated_at = now() WHERE c.id = $1 RETURNING {CHAPTER_COLUMNS}"
    )))
    .bind(id)
    .bind(f.volume_id)
    .bind(f.number)
    .bind(f.title)
    .bind(f.language)
    .bind(actor)
    .fetch_one(db)
    .await
}

pub async fn set_chapter_status<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    status: ChapterStatus,
    actor: Option<Uuid>,
) -> sqlx::Result<Chapter> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "UPDATE chapters c SET publication_status = $2, updated_by = COALESCE($3, c.updated_by), \
           updated_at = now(), scheduled_at = NULL, \
           published_at = CASE WHEN $2 = 'published' THEN COALESCE(c.published_at, now()) ELSE c.published_at END \
         WHERE c.id = $1 RETURNING {CHAPTER_COLUMNS}"
    )))
    .bind(id)
    .bind(status)
    .bind(actor)
    .fetch_one(db)
    .await
}

pub async fn set_chapter_deleted<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    deleted: bool,
    actor: Option<Uuid>,
) -> sqlx::Result<Chapter> {
    sqlx::query_as::<_, Chapter>(AssertSqlSafe(format!(
        "UPDATE chapters c SET deleted_at = CASE WHEN $2 THEN now() ELSE NULL END, updated_by = $3, \
         scheduled_at = NULL, \
         updated_at = now() WHERE c.id = $1 RETURNING {CHAPTER_COLUMNS}"
    )))
    .bind(id)
    .bind(deleted)
    .bind(actor)
    .fetch_one(db)
    .await
}

/// Assigns positions 1..n following `ordered_ids`.
pub async fn reorder_chapters(
    conn: &mut PgConnection,
    work_id: Uuid,
    ordered_ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE chapters c SET position = t.o::int, updated_at = now() \
         FROM unnest($2::uuid[]) WITH ORDINALITY AS t(id, o) WHERE c.id = t.id AND c.work_id = $1",
    )
    .bind(work_id)
    .bind(ordered_ids)
    .execute(conn)
    .await
    .map(|_| ())
}

/// Puts a chapter just created at the end before the first one with a bigger
/// number, for who can't change the reading order by hand.
pub async fn place_by_number(conn: &mut PgConnection, ch: Chapter) -> sqlx::Result<Chapter> {
    let at: Option<i32> = sqlx::query_scalar(
        "SELECT min(position) FROM chapters WHERE work_id = $1 AND id <> $2 AND deleted_at IS NULL AND number > $3",
    )
    .bind(ch.work_id)
    .bind(ch.id)
    .bind(ch.number)
    .fetch_one(&mut *conn)
    .await?;
    let Some(at) = at else {
        return Ok(ch);
    };
    sqlx::query(
        "UPDATE chapters SET position = CASE WHEN id = $2 THEN $3 ELSE position + 1 END \
         WHERE work_id = $1 AND (id = $2 OR position >= $3)",
    )
    .bind(ch.work_id)
    .bind(ch.id)
    .bind(at)
    .execute(conn)
    .await?;
    Ok(Chapter { position: at, ..ch })
}

/// IDs of live chapters of a work.
pub async fn live_chapter_ids<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT id FROM chapters WHERE work_id = $1 AND deleted_at IS NULL")
        .bind(work_id)
        .fetch_all(db)
        .await
}

/// Recomputes `works.last_chapter_at` from public chapters.
pub async fn refresh_work_last_chapter<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE works SET last_chapter_at = (SELECT max(published_at) FROM chapters \
           WHERE work_id = $1 AND deleted_at IS NULL AND publication_status = 'published') WHERE id = $1",
    )
    .bind(work_id)
    .execute(db)
    .await
    .map(|_| ())
}

// ----- pages & media ---------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PageWithMedia {
    pub page_id: Uuid,
    pub chapter_id: Uuid,
    pub page_number: i32,
    #[sqlx(flatten)]
    pub media: Media,
}

pub async fn pages_of<'e>(
    db: impl PgExecutor<'e>,
    chapter_id: Uuid,
) -> sqlx::Result<Vec<PageWithMedia>> {
    sqlx::query_as::<_, PageWithMedia>(AssertSqlSafe(format!(
        "SELECT p.id AS page_id, p.chapter_id, p.page_number, {MEDIA_COLUMNS} \
         FROM pages p JOIN media m ON m.id = p.media_id WHERE p.chapter_id = $1 ORDER BY p.page_number"
    )))
    .bind(chapter_id)
    .fetch_all(db)
    .await
}

pub async fn page_ids_of<'e>(db: impl PgExecutor<'e>, chapter_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT id FROM pages WHERE chapter_id = $1 ORDER BY page_number")
        .bind(chapter_id)
        .fetch_all(db)
        .await
}

pub struct NewMedia<'a> {
    pub id: Uuid,
    pub kind: MediaKind,
    pub storage_key: &'a str,
    pub content_type: &'a str,
    pub byte_size: i64,
    pub width: i32,
    pub height: i32,
    pub checksum_sha256: &'a str,
    pub original_filename: Option<&'a str>,
    pub created_by: Option<Uuid>,
    /// Whose space it uses.
    pub group_id: Option<Uuid>,
}

pub async fn insert_media<'e>(db: impl PgExecutor<'e>, m: &NewMedia<'_>) -> sqlx::Result<Media> {
    sqlx::query_as::<_, Media>(AssertSqlSafe(format!(
        "INSERT INTO media AS m (id, kind, storage_key, content_type, byte_size, width, height, \
           checksum_sha256, original_filename, created_by, group_id, copies_state) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11, \
           CASE WHEN $2 = 'page' THEN 'waiting' ELSE 'none' END) \
         RETURNING {MEDIA_COLUMNS}"
    )))
    .bind(m.id)
    .bind(m.kind)
    .bind(m.storage_key)
    .bind(m.content_type)
    .bind(m.byte_size)
    .bind(m.width)
    .bind(m.height)
    .bind(m.checksum_sha256)
    .bind(m.original_filename)
    .bind(m.created_by)
    .bind(m.group_id)
    .fetch_one(db)
    .await
}

/// Records the resized copies of an image (replaces any previous list): done.
pub async fn set_media_variants<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    variants: &[domain::content::MediaVariant],
) -> sqlx::Result<()> {
    sqlx::query("UPDATE media SET variants = $2, copies_state = 'done' WHERE id = $1")
        .bind(id)
        .bind(sqlx::types::Json(variants))
        .execute(db)
        .await?;
    Ok(())
}

/// Live covers that have no resized copies yet (for `api media-variants`).
pub async fn covers_without_variants<'e>(
    db: impl PgExecutor<'e>,
    limit: i64,
) -> sqlx::Result<Vec<Media>> {
    sqlx::query_as::<_, Media>(AssertSqlSafe(format!(
        "SELECT {MEDIA_COLUMNS} FROM media m \
         WHERE m.kind = 'cover' AND m.deleted_at IS NULL AND m.variants = '[]'::jsonb \
         ORDER BY m.created_at LIMIT $1"
    )))
    .bind(limit)
    .fetch_all(db)
    .await
}

/// A page waiting for its copies. It leaves the line first, so that one that
/// can't be handled is not tried forever: `api media-variants` finds it.
pub async fn take_waiting_page<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Option<Media>> {
    sqlx::query_as::<_, Media>(AssertSqlSafe(format!(
        "UPDATE media m SET copies_state = 'none' WHERE m.id = ( \
           SELECT id FROM media WHERE copies_state = 'waiting' ORDER BY id \
           LIMIT 1 FOR UPDATE SKIP LOCKED) \
         RETURNING {MEDIA_COLUMNS}"
    )))
    .fetch_optional(db)
    .await
}

/// Live pages after `after` whose copies were never made (for `api media-variants`).
pub async fn pages_without_copies<'e>(
    db: impl PgExecutor<'e>,
    after: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<Media>> {
    sqlx::query_as::<_, Media>(AssertSqlSafe(format!(
        "SELECT {MEDIA_COLUMNS} FROM media m \
         WHERE m.kind = 'page' AND m.deleted_at IS NULL AND m.copies_state = 'none' AND m.id > $1 \
         ORDER BY m.id LIMIT $2"
    )))
    .bind(after)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn find_media_many<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
) -> sqlx::Result<Vec<Media>> {
    sqlx::query_as::<_, Media>(AssertSqlSafe(format!(
        "SELECT {MEDIA_COLUMNS} FROM media m WHERE m.id = ANY($1)"
    )))
    .bind(ids)
    .fetch_all(db)
    .await
}

pub async fn insert_page<'e>(
    db: impl PgExecutor<'e>,
    chapter_id: Uuid,
    media_id: Uuid,
    number: i32,
) -> sqlx::Result<Page> {
    sqlx::query_as::<_, Page>(
        "INSERT INTO pages (id, chapter_id, media_id, page_number) VALUES ($1, $2, $3, $4) \
         RETURNING id, chapter_id, media_id, page_number, created_at",
    )
    .bind(Uuid::now_v7())
    .bind(chapter_id)
    .bind(media_id)
    .bind(number)
    .fetch_one(db)
    .await
}

/// Renumbers pages 1..n following `ordered_ids` (constraint deferred within the transaction).
pub async fn renumber_pages(
    conn: &mut PgConnection,
    chapter_id: Uuid,
    ordered_ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query("SET CONSTRAINTS uq_pages_chapter_number DEFERRED")
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "UPDATE pages p SET page_number = t.o::int FROM unnest($2::uuid[]) WITH ORDINALITY AS t(id, o) \
         WHERE p.id = t.id AND p.chapter_id = $1",
    )
    .bind(chapter_id)
    .bind(ordered_ids)
    .execute(&mut *conn)
    .await?;
    sync_page_count(conn, chapter_id).await
}

pub async fn sync_page_count(conn: &mut PgConnection, chapter_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE chapters SET page_count = (SELECT count(*) FROM pages WHERE chapter_id = $1), updated_at = now() WHERE id = $1")
        .bind(chapter_id)
        .execute(conn)
        .await
        .map(|_| ())
}

/// Deletes pages of a chapter, returning their media ids.
pub async fn delete_pages(
    conn: &mut PgConnection,
    chapter_id: Uuid,
    page_ids: &[Uuid],
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "DELETE FROM pages WHERE chapter_id = $1 AND id = ANY($2) RETURNING media_id",
    )
    .bind(chapter_id)
    .bind(page_ids)
    .fetch_all(conn)
    .await
}

/// Media soft-deleted more than `days` ago and no longer referenced.
pub async fn garbage_media<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
    limit: i64,
) -> sqlx::Result<Vec<Media>> {
    sqlx::query_as::<_, Media>(AssertSqlSafe(format!(
        "SELECT {MEDIA_COLUMNS} FROM media m WHERE m.deleted_at < now() - make_interval(days => $1) \
         AND NOT EXISTS (SELECT 1 FROM pages p WHERE p.media_id = m.id) \
         AND NOT EXISTS (SELECT 1 FROM works w WHERE w.cover_media_id = m.id) \
         AND NOT EXISTS (SELECT 1 FROM ads a WHERE m.id IN (a.image_id, a.mobile_image_id)) \
         AND NOT EXISTS (SELECT 1 FROM scan_groups g WHERE g.logo_media_id = m.id) LIMIT $2"
    )))
    .bind(days)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn delete_media_row<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM media WHERE id = $1")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

/// Live works with their cover id (seed helper).
pub async fn live_work_covers<'e>(
    db: impl PgExecutor<'e>,
) -> sqlx::Result<Vec<(Uuid, Option<Uuid>, String)>> {
    sqlx::query_as(
        "SELECT id, cover_media_id, title FROM works WHERE deleted_at IS NULL ORDER BY id",
    )
    .fetch_all(db)
    .await
}

/// Live chapters of a work that have no pages yet (seed helper).
pub async fn empty_chapters<'e>(db: impl PgExecutor<'e>, work_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM chapters WHERE work_id = $1 AND deleted_at IS NULL AND page_count = 0 ORDER BY position",
    )
    .bind(work_id)
    .fetch_all(db)
    .await
}
