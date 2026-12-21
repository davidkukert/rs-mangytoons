use domain::catalog::Work;
use sqlx::PgExecutor;
use uuid::Uuid;

pub const WORK_COLUMNS: &str = "id, slug, title, alt_titles, synopsis, work_type, status, \
    publication_status, original_language, origin_country, release_year, content_rating, \
    reading_direction, cover_media_id, metadata, view_count, published_at, last_chapter_at, \
    created_by, updated_by, created_at, updated_at, deleted_at";

pub async fn find_by_id<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Work>> {
    sqlx::query_as::<_, Work>(&format!("SELECT {WORK_COLUMNS} FROM works WHERE id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn find_by_slug<'e>(db: impl PgExecutor<'e>, slug: &str) -> sqlx::Result<Option<Work>> {
    sqlx::query_as::<_, Work>(&format!(
        "SELECT {WORK_COLUMNS} FROM works WHERE slug = $1 AND deleted_at IS NULL"
    ))
    .bind(slug)
    .fetch_optional(db)
    .await
}
