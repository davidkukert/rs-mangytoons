//! Which chapters may be kept for offline reading.

use sqlx::PgExecutor;
use uuid::Uuid;

use super::content::PageWithMedia;

/// `None`: no such work.
pub async fn allowed<'e>(db: impl PgExecutor<'e>, work: Uuid) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar("SELECT downloads_allowed FROM works WHERE id = $1")
        .bind(work)
        .fetch_optional(db)
        .await
}

/// `true` when something changed.
pub async fn set_allowed<'e>(
    db: impl PgExecutor<'e>,
    work: Uuid,
    allowed: bool,
) -> sqlx::Result<bool> {
    sqlx::query("UPDATE works SET downloads_allowed = $2 WHERE id = $1 AND downloads_allowed <> $2")
        .bind(work)
        .bind(allowed)
        .execute(db)
        .await
        .map(|r| r.rows_affected() == 1)
}

const OPEN: &str = "c.deleted_at IS NULL AND c.publication_status = 'published' \
    AND w.deleted_at IS NULL AND w.publication_status = 'published' AND NOT w.off_air AND w.downloads_allowed";

/// The ones that are still published, in works that allow it.
pub async fn still_allowed<'e>(
    db: impl PgExecutor<'e>,
    chapters: &[Uuid],
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT c.id FROM chapters c JOIN works w ON w.id = c.work_id WHERE c.id = ANY($1) AND {OPEN}"
    )))
    .bind(chapters)
    .fetch_all(db)
    .await
}

/// A page of a chapter that may be kept.
pub async fn page<'e>(
    db: impl PgExecutor<'e>,
    chapter: Uuid,
    number: i32,
) -> sqlx::Result<Option<PageWithMedia>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT p.id AS page_id, p.chapter_id, p.page_number, {} FROM pages p JOIN media m ON m.id = p.media_id \
         JOIN chapters c ON c.id = p.chapter_id JOIN works w ON w.id = c.work_id \
         WHERE p.chapter_id = $1 AND p.page_number = $2 AND {OPEN}",
        super::content::MEDIA_COLUMNS
    )))
    .bind(chapter)
    .bind(number)
    .fetch_optional(db)
    .await
}
