use domain::catalog::Creator;
use sqlx::AssertSqlSafe;
use sqlx::{PgExecutor, Postgres, QueryBuilder};
use uuid::Uuid;

pub const CREATOR_COLUMNS: &str =
    "c.id, c.slug, c.name, c.alt_names, c.bio, c.created_at, c.updated_at, c.deleted_at";

#[derive(Debug, Clone, Default)]
pub struct CreatorQuery {
    pub search: Option<String>,
    pub include_deleted: bool,
    pub only_deleted: bool,
    /// Keyset cursor on (lower(name), id).
    pub after: Option<(String, Uuid)>,
    pub limit: i64,
}

fn push_filters(qb: &mut QueryBuilder<Postgres>, q: &CreatorQuery) {
    qb.push(" WHERE TRUE");
    if q.only_deleted {
        qb.push(" AND c.deleted_at IS NOT NULL");
    } else if !q.include_deleted {
        qb.push(" AND c.deleted_at IS NULL");
    }
    if let Some(s) = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!(
            "%{}%",
            s.to_lowercase().replace('%', "\\%").replace('_', "\\_")
        );
        qb.push(" AND lower(c.name) LIKE ").push_bind(pattern);
    }
}

pub async fn search<'e>(db: impl PgExecutor<'e>, q: &CreatorQuery) -> sqlx::Result<Vec<Creator>> {
    let mut qb = QueryBuilder::new(format!("SELECT {CREATOR_COLUMNS} FROM creators c"));
    push_filters(&mut qb, q);
    if let Some((name, id)) = &q.after {
        qb.push(" AND (lower(c.name), c.id) > (")
            .push_bind(name.clone())
            .push(", ")
            .push_bind(*id)
            .push(")");
    }
    qb.push(" ORDER BY lower(c.name), c.id LIMIT ")
        .push_bind(q.limit);
    qb.build_query_as::<Creator>().fetch_all(db).await
}

pub async fn count<'e>(db: impl PgExecutor<'e>, q: &CreatorQuery) -> sqlx::Result<i64> {
    let mut qb = QueryBuilder::new("SELECT count(*) FROM creators c");
    push_filters(&mut qb, q);
    qb.build_query_scalar::<i64>().fetch_one(db).await
}

pub async fn find<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Creator>> {
    sqlx::query_as::<_, Creator>(AssertSqlSafe(format!(
        "SELECT {CREATOR_COLUMNS} FROM creators c WHERE c.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn upsert<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    slug: &str,
    name: &str,
    alt_names: &[String],
    bio: &str,
) -> sqlx::Result<Creator> {
    sqlx::query_as::<_, Creator>(AssertSqlSafe(format!(
        "INSERT INTO creators AS c (id, slug, name, alt_names, bio) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (id) DO UPDATE SET slug = EXCLUDED.slug, name = EXCLUDED.name, \
           alt_names = EXCLUDED.alt_names, bio = EXCLUDED.bio, updated_at = now() \
         RETURNING {CREATOR_COLUMNS}"
    )))
    .bind(id)
    .bind(slug)
    .bind(name)
    .bind(alt_names)
    .bind(bio)
    .fetch_one(db)
    .await
}

pub async fn set_deleted<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    deleted: bool,
) -> sqlx::Result<Option<Creator>> {
    sqlx::query_as::<_, Creator>(AssertSqlSafe(format!(
        "UPDATE creators c SET deleted_at = CASE WHEN $2 THEN now() ELSE NULL END, updated_at = now() \
         WHERE c.id = $1 RETURNING {CREATOR_COLUMNS}"
    )))
    .bind(id)
    .bind(deleted)
    .fetch_optional(db)
    .await
}

pub async fn count_live<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM creators WHERE id = ANY($1) AND deleted_at IS NULL")
        .bind(ids)
        .fetch_one(db)
        .await
}
