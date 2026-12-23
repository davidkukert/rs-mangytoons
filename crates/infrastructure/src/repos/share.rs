//! What anyone may find of the site, without signing in.

use chrono::NaiveDate;
use domain::content::Media;
use sqlx::{AssertSqlSafe, PgExecutor};
use uuid::Uuid;

use super::{content::MEDIA_COLUMNS, showcase::PUBLIC_WORK};

/// The protocol's limit for one file.
const MAX_URLS: i64 = 50_000;

/// Paths of the works and collections, with the day of the last change.
/// Works for adults stay out.
pub async fn sitemap<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<(String, NaiveDate)>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT '/obras/' || w.slug, GREATEST(w.updated_at, w.last_chapter_at)::date AS day \
           FROM works w WHERE {PUBLIC_WORK} AND w.content_rating <> 'mature' \
         UNION ALL \
         SELECT '/colecoes/' || c.slug, c.updated_at::date FROM collections c \
           WHERE c.is_published AND EXISTS (SELECT 1 FROM collection_works cw \
             JOIN works w ON w.id = cw.work_id WHERE cw.collection_id = c.id AND {PUBLIC_WORK}) \
         ORDER BY day DESC LIMIT {MAX_URLS}"
    )))
    .fetch_all(db)
    .await
}

/// The cover, while some public work that isn't for adults uses it.
pub async fn cover<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Media>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {MEDIA_COLUMNS} FROM media m WHERE m.id = $1 AND m.deleted_at IS NULL \
           AND EXISTS (SELECT 1 FROM works w WHERE w.cover_media_id = m.id \
             AND {PUBLIC_WORK} AND w.content_rating <> 'mature')"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}
