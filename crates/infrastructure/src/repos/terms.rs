use std::collections::HashMap;

use domain::catalog::{TaxonomyKind, Term};
use sqlx::PgExecutor;
use uuid::Uuid;

pub const TERM_COLUMNS: &str =
    "t.id, t.slug, t.name, t.description, t.created_at, t.updated_at, t.deleted_at";

/// Lists genres, categories or tags ordered by name.
pub async fn list<'e>(
    db: impl PgExecutor<'e>,
    kind: TaxonomyKind,
    include_deleted: bool,
) -> sqlx::Result<Vec<Term>> {
    let filter = if include_deleted {
        ""
    } else {
        "WHERE t.deleted_at IS NULL"
    };
    sqlx::query_as::<_, Term>(&format!(
        "SELECT {TERM_COLUMNS} FROM {} t {filter} ORDER BY lower(t.name), t.id",
        kind.table()
    ))
    .fetch_all(db)
    .await
}

/// Terms of `kind` attached to each work.
pub async fn for_works<'e>(
    db: impl PgExecutor<'e>,
    kind: TaxonomyKind,
    work_ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Vec<Term>>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        work_id: Uuid,
        #[sqlx(flatten)]
        term: Term,
    }
    let rows = sqlx::query_as::<_, Row>(&format!(
        "SELECT l.work_id, {TERM_COLUMNS} FROM {link} l JOIN {table} t ON t.id = l.{col} \
         WHERE l.work_id = ANY($1) AND t.deleted_at IS NULL ORDER BY lower(t.name)",
        link = kind.link_table(),
        table = kind.table(),
        col = kind.link_column(),
    ))
    .bind(work_ids)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<Term>> = HashMap::new();
    for row in rows {
        out.entry(row.work_id).or_default().push(row.term);
    }
    Ok(out)
}
