use domain::catalog::{TaxonomyKind, Term};
use sqlx::PgExecutor;

const TERM_COLUMNS: &str = "id, slug, name, description, created_at, updated_at, deleted_at";

/// Lists genres, categories or tags ordered by name.
pub async fn list<'e>(
    db: impl PgExecutor<'e>,
    kind: TaxonomyKind,
    include_deleted: bool,
) -> sqlx::Result<Vec<Term>> {
    let filter = if include_deleted {
        ""
    } else {
        "WHERE deleted_at IS NULL"
    };
    sqlx::query_as::<_, Term>(&format!(
        "SELECT {TERM_COLUMNS} FROM {} {filter} ORDER BY lower(name), id",
        kind.table()
    ))
    .fetch_all(db)
    .await
}
