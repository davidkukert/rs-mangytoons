//! Texts of the public pages. Versions are only added.

use domain::{page::SitePage, Timestamp};
use sqlx::PgExecutor;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PageVersion {
    /// Empty: the text that comes with the site.
    pub body: Option<String>,
    pub created_at: Timestamp,
}

/// `None`: never changed.
pub async fn latest<'e>(
    db: impl PgExecutor<'e>,
    page: SitePage,
) -> sqlx::Result<Option<PageVersion>> {
    sqlx::query_as(
        "SELECT body, created_at FROM page_versions WHERE page = $1 \
         ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .bind(page.as_str())
    .fetch_optional(db)
    .await
}

pub async fn add<'e>(
    db: impl PgExecutor<'e>,
    page: SitePage,
    body: Option<&str>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO page_versions (id, page, body, created_by) VALUES ($1, $2, $3, $4)")
        .bind(domain::new_id())
        .bind(page.as_str())
        .bind(body)
        .bind(by)
        .execute(db)
        .await?;
    Ok(())
}
