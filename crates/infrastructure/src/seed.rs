//! Development seed data. Idempotent: safe to run repeatedly.
//! Contains only fictional sample content and no credentials.

use sqlx::PgPool;

const CATALOG_SQL: &str = include_str!("../seeds/dev_catalog.sql");

pub async fn seed_catalog(db: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(CATALOG_SQL).execute(db).await?;
    Ok(())
}
