use sqlx::AssertSqlSafe;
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
    sqlx::query_as::<_, Term>(AssertSqlSafe(format!(
        "SELECT {TERM_COLUMNS} FROM {} t {filter} ORDER BY lower(t.name), t.id",
        kind.table()
    )))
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
    let rows = sqlx::query_as::<_, Row>(AssertSqlSafe(format!(
        "SELECT l.work_id, {TERM_COLUMNS} FROM {link} l JOIN {table} t ON t.id = l.{col} \
         WHERE l.work_id = ANY($1) AND t.deleted_at IS NULL ORDER BY lower(t.name)",
        link = kind.link_table(),
        table = kind.table(),
        col = kind.link_column(),
    )))
    .bind(work_ids)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<Term>> = HashMap::new();
    for row in rows {
        out.entry(row.work_id).or_default().push(row.term);
    }
    Ok(out)
}

pub async fn find<'e>(
    db: impl PgExecutor<'e>,
    kind: TaxonomyKind,
    id: Uuid,
) -> sqlx::Result<Option<Term>> {
    sqlx::query_as::<_, Term>(AssertSqlSafe(format!(
        "SELECT {TERM_COLUMNS} FROM {} t WHERE t.id = $1",
        kind.table()
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn upsert<'e>(
    db: impl PgExecutor<'e>,
    kind: TaxonomyKind,
    id: Uuid,
    slug: &str,
    name: &str,
    description: &str,
) -> sqlx::Result<Term> {
    sqlx::query_as::<_, Term>(AssertSqlSafe(format!(
        "INSERT INTO {table} AS t (id, slug, name, description) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (id) DO UPDATE SET slug = EXCLUDED.slug, name = EXCLUDED.name, \
           description = EXCLUDED.description, updated_at = now() RETURNING {TERM_COLUMNS}",
        table = kind.table()
    )))
    .bind(id)
    .bind(slug)
    .bind(name)
    .bind(description)
    .fetch_one(db)
    .await
}

pub async fn set_deleted<'e>(
    db: impl PgExecutor<'e>,
    kind: TaxonomyKind,
    id: Uuid,
    deleted: bool,
) -> sqlx::Result<Option<Term>> {
    sqlx::query_as::<_, Term>(AssertSqlSafe(format!(
        "UPDATE {} t SET deleted_at = CASE WHEN $2 THEN now() ELSE NULL END, updated_at = now() \
         WHERE t.id = $1 RETURNING {TERM_COLUMNS}",
        kind.table()
    )))
    .bind(id)
    .bind(deleted)
    .fetch_optional(db)
    .await
}

/// Number of live terms among `ids` (consistency check).
pub async fn count_live<'e>(
    db: impl PgExecutor<'e>,
    kind: TaxonomyKind,
    ids: &[Uuid],
) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {} WHERE id = ANY($1) AND deleted_at IS NULL",
        kind.table()
    )))
    .bind(ids)
    .fetch_one(db)
    .await
}
