//! Development seed orchestration.

use infrastructure::Db;

use crate::AppResult;

/// Inserts fictional catalog data (genres, creators, works, chapters).
pub async fn run(db: &Db) -> AppResult<()> {
    infrastructure::seed::seed_catalog(db).await?;
    tracing::info!("catalog seed applied");
    Ok(())
}
