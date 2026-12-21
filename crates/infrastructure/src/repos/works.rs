use std::collections::HashMap;

use domain::catalog::{CreatorRole, PublicationStatus, Work, WorkStatus, WorkType};
use sqlx::{PgExecutor, Postgres, QueryBuilder};
use uuid::Uuid;

pub const WORK_COLUMNS: &str = "w.id, w.slug, w.title, w.alt_titles, w.synopsis, w.work_type, \
    w.status, w.publication_status, w.original_language, w.origin_country, w.release_year, \
    w.content_rating, w.reading_direction, w.cover_media_id, w.metadata, w.view_count, \
    w.published_at, w.last_chapter_at, w.created_by, w.updated_by, w.created_at, w.updated_at, \
    w.deleted_at";

/// Ordering options for work listings. Each one is keyset-paginated on
/// `(sort expression, id)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkSort {
    TitleAsc,
    #[default]
    UpdatedDesc,
    CreatedDesc,
    Popular,
    LatestChapter,
}

impl WorkSort {
    /// (SQL expression, SQL cast type for the cursor value, descending?)
    fn spec(self) -> (&'static str, &'static str, bool) {
        match self {
            WorkSort::TitleAsc => ("lower(w.title)", "text", false),
            WorkSort::UpdatedDesc => ("w.updated_at", "timestamptz", true),
            WorkSort::CreatedDesc => ("w.created_at", "timestamptz", true),
            WorkSort::Popular => ("w.view_count", "bigint", true),
            WorkSort::LatestChapter => (
                "COALESCE(w.last_chapter_at, 'epoch'::timestamptz)",
                "timestamptz",
                true,
            ),
        }
    }
}

/// Which works are visible to the caller.
#[derive(Debug, Clone, Default)]
pub struct Visibility {
    /// Restrict to these publication statuses (empty = published only).
    pub publication: Vec<PublicationStatus>,
    pub include_deleted: bool,
    pub only_deleted: bool,
}

#[derive(Debug, Clone, Default)]
pub struct WorkQuery {
    pub search: Option<String>,
    pub types: Vec<WorkType>,
    pub statuses: Vec<WorkStatus>,
    /// Works must have *all* listed genres.
    pub genre_ids: Vec<Uuid>,
    pub category_ids: Vec<Uuid>,
    pub tag_ids: Vec<Uuid>,
    pub creator_id: Option<Uuid>,
    pub language: Option<String>,
    pub visibility: Visibility,
    pub sort: WorkSort,
    pub after: Option<(String, Uuid)>,
    pub limit: i64,
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn push_filters<'a>(qb: &mut QueryBuilder<'a, Postgres>, q: &'a WorkQuery) {
    qb.push(" WHERE TRUE");
    let vis = &q.visibility;
    if vis.only_deleted {
        qb.push(" AND w.deleted_at IS NOT NULL");
    } else if !vis.include_deleted {
        qb.push(" AND w.deleted_at IS NULL");
    }
    let publication: Vec<&str> = if vis.publication.is_empty() {
        vec![PublicationStatus::Published.as_str()]
    } else {
        vis.publication.iter().map(|p| p.as_str()).collect()
    };
    qb.push(" AND w.publication_status = ANY(")
        .push_bind(publication)
        .push(")");

    if let Some(search) = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like(&search.to_lowercase()));
        qb.push(" AND (w.search_text LIKE ")
            .push_bind(pattern.clone())
            .push(" OR EXISTS (SELECT 1 FROM work_creators wc JOIN creators c ON c.id = wc.creator_id WHERE wc.work_id = w.id AND c.deleted_at IS NULL AND lower(c.name) LIKE ")
            .push_bind(pattern)
            .push("))");
    }
    if !q.types.is_empty() {
        let v: Vec<&str> = q.types.iter().map(|t| t.as_str()).collect();
        qb.push(" AND w.work_type = ANY(").push_bind(v).push(")");
    }
    if !q.statuses.is_empty() {
        let v: Vec<&str> = q.statuses.iter().map(|t| t.as_str()).collect();
        qb.push(" AND w.status = ANY(").push_bind(v).push(")");
    }
    for (ids, table, column) in [
        (&q.genre_ids, "work_genres", "genre_id"),
        (&q.category_ids, "work_categories", "category_id"),
        (&q.tag_ids, "work_tags", "tag_id"),
    ] {
        if !ids.is_empty() {
            qb.push(format!(
                " AND (SELECT count(DISTINCT x.{column}) FROM {table} x WHERE x.work_id = w.id AND x.{column} = ANY("
            ))
            .push_bind(ids.clone())
            .push(format!(")) = {}", ids.len()));
        }
    }
    if let Some(creator) = q.creator_id {
        qb.push(" AND EXISTS (SELECT 1 FROM work_creators wc WHERE wc.work_id = w.id AND wc.creator_id = ")
            .push_bind(creator)
            .push(")");
    }
    if let Some(lang) = &q.language {
        qb.push(" AND w.original_language = ")
            .push_bind(lang.clone());
    }
}

/// A work together with the text form of its sort key (used for cursors).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SortedWork {
    #[sqlx(flatten)]
    pub work: Work,
    pub sort_key: String,
}

/// Lists works matching `q`, returning up to `q.limit` rows.
pub async fn search<'e>(db: impl PgExecutor<'e>, q: &WorkQuery) -> sqlx::Result<Vec<SortedWork>> {
    let (expr, cast, desc) = q.sort.spec();
    let mut qb = QueryBuilder::<Postgres>::new(format!(
        "SELECT {WORK_COLUMNS}, ({expr})::text AS sort_key FROM works w"
    ));
    push_filters(&mut qb, q);
    if let Some((value, id)) = &q.after {
        let op = if desc { "<" } else { ">" };
        qb.push(format!(" AND ({expr}, w.id) {op} ("))
            .push_bind(value.clone())
            .push(format!("::{cast}, "))
            .push_bind(*id)
            .push(")");
    }
    let dir = if desc { "DESC" } else { "ASC" };
    qb.push(format!(" ORDER BY {expr} {dir}, w.id {dir} LIMIT "))
        .push_bind(q.limit);
    qb.build_query_as::<SortedWork>().fetch_all(db).await
}

pub async fn count<'e>(db: impl PgExecutor<'e>, q: &WorkQuery) -> sqlx::Result<i64> {
    let mut qb = QueryBuilder::<Postgres>::new("SELECT count(*) FROM works w");
    push_filters(&mut qb, q);
    qb.build_query_scalar::<i64>().fetch_one(db).await
}

pub async fn find_by_id<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Work>> {
    sqlx::query_as::<_, Work>(&format!(
        "SELECT {WORK_COLUMNS} FROM works w WHERE w.id = $1"
    ))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn find_by_slug<'e>(db: impl PgExecutor<'e>, slug: &str) -> sqlx::Result<Option<Work>> {
    sqlx::query_as::<_, Work>(&format!(
        "SELECT {WORK_COLUMNS} FROM works w WHERE w.slug = $1 AND w.deleted_at IS NULL"
    ))
    .bind(slug)
    .fetch_optional(db)
    .await
}

pub async fn find_many<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<Vec<Work>> {
    sqlx::query_as::<_, Work>(&format!(
        "SELECT {WORK_COLUMNS} FROM works w WHERE w.id = ANY($1)"
    ))
    .bind(ids)
    .fetch_all(db)
    .await
}

/// Creators linked to the given works, grouped by work, in display order.
pub async fn creators_for_works<'e>(
    db: impl PgExecutor<'e>,
    work_ids: &[Uuid],
    role: CreatorRole,
) -> sqlx::Result<HashMap<Uuid, Vec<domain::catalog::Creator>>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        work_id: Uuid,
        #[sqlx(flatten)]
        creator: domain::catalog::Creator,
    }
    let rows = sqlx::query_as::<_, Row>(
        "SELECT wc.work_id, c.id, c.slug, c.name, c.alt_names, c.bio, c.created_at, c.updated_at, c.deleted_at \
         FROM work_creators wc JOIN creators c ON c.id = wc.creator_id \
         WHERE wc.work_id = ANY($1) AND wc.role = $2 AND c.deleted_at IS NULL \
         ORDER BY wc.position, lower(c.name)",
    )
    .bind(work_ids)
    .bind(role)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<_>> = HashMap::new();
    for row in rows {
        out.entry(row.work_id).or_default().push(row.creator);
    }
    Ok(out)
}
