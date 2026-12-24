use sqlx::AssertSqlSafe;
use std::collections::HashMap;

use domain::catalog::{CreatorRole, PublicationStatus, Work, WorkStatus, WorkType};
use sqlx::{PgExecutor, Postgres, QueryBuilder};
use uuid::Uuid;

pub const WORK_COLUMNS: &str = "w.id, w.slug, w.title, w.alt_titles, w.synopsis, w.synopsis_untranslated, w.share_title, w.share_description, w.show_schedule, w.off_air, w.work_type, \
    w.status, w.publication_status, w.original_language, w.origin_country, w.release_year, \
    w.content_rating, w.reading_direction, w.cover_media_id, w.metadata, w.view_count, w.rating_count, w.rating_sum, \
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
    TopRated,
}

impl WorkSort {
    /// (SQL expression, SQL cast type for the cursor value, descending?)
    fn spec(self) -> (&'static str, &'static str, bool) {
        match self {
            WorkSort::TitleAsc => ("lower(w.title)", "text", false),
            WorkSort::UpdatedDesc => ("w.updated_at", "timestamptz", true),
            WorkSort::CreatedDesc => ("w.created_at", "timestamptz", true),
            WorkSort::Popular => ("w.view_count", "bigint", true),
            WorkSort::TopRated => ("w.rating_rank", "numeric", true),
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
    /// Works for adults while those are off.
    pub include_off_air: bool,
}

#[derive(Debug, Clone, Default)]
pub struct WorkQuery {
    pub search: Option<String>,
    /// Accept small typos, and the words in any order.
    pub forgiving: bool,
    pub types: Vec<WorkType>,
    pub statuses: Vec<WorkStatus>,
    /// Works must have *all* listed genres.
    pub genre_ids: Vec<Uuid>,
    /// Works must have *none* of these.
    pub without_genre_ids: Vec<Uuid>,
    pub category_ids: Vec<Uuid>,
    pub tag_ids: Vec<Uuid>,
    pub creator_id: Option<Uuid>,
    /// Works with a public chapter of this group.
    pub group_id: Option<Uuid>,
    pub language: Option<String>,
    pub visibility: Visibility,
    pub sort: WorkSort,
    pub after: Option<(String, Uuid)>,
    pub limit: i64,
}

fn push_filters(qb: &mut QueryBuilder<Postgres>, q: &WorkQuery) {
    qb.push(" WHERE TRUE");
    let vis = &q.visibility;
    if vis.only_deleted {
        qb.push(" AND w.deleted_at IS NOT NULL");
    } else if !vis.include_deleted {
        qb.push(" AND w.deleted_at IS NULL");
    }
    if !vis.include_off_air {
        qb.push(" AND NOT w.off_air");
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
        if q.forgiving {
            // every word typed is close to one of the titles or of the people;
            // the tiny ones ("de", "of") only matter when alone. The first 8.
            qb.push(" AND NOT EXISTS (SELECT 1 FROM unnest((string_to_array(search_fold(")
                .push_bind(search.to_string())
                .push(
                    "), ' '))[1:8]) q(word) WHERE (length(q.word) > 2 OR search_fold(",
                )
                .push_bind(search.to_string())
                .push(
                    ") !~ '[^ ]{3}') AND NOT EXISTS (SELECT 1 FROM unnest(string_to_array(w.search_folded || ' ' || COALESCE(( \
                       SELECT string_agg(search_fold(c.name), ' ') FROM work_creators wc JOIN creators c ON c.id = wc.creator_id \
                       WHERE wc.work_id = w.id AND c.deleted_at IS NULL), ''), ' ')) t(word) WHERE search_close(q.word, t.word)))",
                );
        } else {
            qb.push(" AND (w.search_folded LIKE '%' || search_fold(")
                .push_bind(search.to_string())
                .push(") || '%' OR EXISTS (SELECT 1 FROM work_creators wc JOIN creators c ON c.id = wc.creator_id WHERE wc.work_id = w.id AND c.deleted_at IS NULL AND search_fold(c.name) LIKE '%' || search_fold(")
                .push_bind(search.to_string())
                .push(") || '%'))");
        }
        // only punctuation: nothing to look for
        qb.push(" AND search_fold(")
            .push_bind(search.to_string())
            .push(") <> ''");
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
    if !q.without_genre_ids.is_empty() {
        qb.push(" AND NOT EXISTS (SELECT 1 FROM work_genres x WHERE x.work_id = w.id AND x.genre_id = ANY(")
            .push_bind(q.without_genre_ids.clone())
            .push("))");
    }
    if let Some(group) = q.group_id {
        qb.push(
            " AND EXISTS (SELECT 1 FROM chapters gc JOIN chapter_groups cg ON cg.chapter_id = gc.id \
               JOIN scan_groups g ON g.id = cg.group_id WHERE gc.work_id = w.id AND gc.deleted_at IS NULL \
               AND gc.publication_status = 'published' AND g.status <> 'suspended' AND g.id = ",
        )
        .push_bind(group)
        .push(")");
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
    sqlx::query_as::<_, Work>(AssertSqlSafe(format!(
        "SELECT {WORK_COLUMNS} FROM works w WHERE w.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn find_by_slug<'e>(db: impl PgExecutor<'e>, slug: &str) -> sqlx::Result<Option<Work>> {
    sqlx::query_as::<_, Work>(AssertSqlSafe(format!(
        "SELECT {WORK_COLUMNS} FROM works w WHERE w.slug = $1 AND w.deleted_at IS NULL"
    )))
    .bind(slug)
    .fetch_optional(db)
    .await
}

pub async fn find_many<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<Vec<Work>> {
    sqlx::query_as::<_, Work>(AssertSqlSafe(format!(
        "SELECT {WORK_COLUMNS} FROM works w WHERE w.id = ANY($1)"
    )))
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

/// Inserts or fully updates the editable columns of a work.
pub async fn upsert<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    d: &domain::catalog::WorkDraft,
    actor: Option<Uuid>,
) -> sqlx::Result<Work> {
    let search_text = Work::build_search_text(&d.title, &d.alt_titles);
    sqlx::query_as::<_, Work>(AssertSqlSafe(format!(
        "INSERT INTO works AS w (id, slug, title, alt_titles, synopsis, work_type, status, \
           original_language, origin_country, release_year, content_rating, reading_direction, \
           metadata, search_text, created_by, updated_by, synopsis_untranslated, share_title, share_description, show_schedule) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$15,$16,$17,$18,$19) \
         ON CONFLICT (id) DO UPDATE SET slug = EXCLUDED.slug, title = EXCLUDED.title, \
           alt_titles = EXCLUDED.alt_titles, synopsis = EXCLUDED.synopsis, \
           synopsis_untranslated = EXCLUDED.synopsis_untranslated, \
           share_title = EXCLUDED.share_title, share_description = EXCLUDED.share_description, \
           show_schedule = EXCLUDED.show_schedule, \
           work_type = EXCLUDED.work_type, status = EXCLUDED.status, \
           original_language = EXCLUDED.original_language, origin_country = EXCLUDED.origin_country, \
           release_year = EXCLUDED.release_year, content_rating = EXCLUDED.content_rating, \
           reading_direction = EXCLUDED.reading_direction, metadata = EXCLUDED.metadata, \
           search_text = EXCLUDED.search_text, updated_by = EXCLUDED.updated_by, updated_at = now() \
         RETURNING {WORK_COLUMNS}"
    )))
    .bind(id)
    .bind(&d.slug)
    .bind(&d.title)
    .bind(&d.alt_titles)
    .bind(&d.synopsis)
    .bind(d.work_type)
    .bind(d.status)
    .bind(&d.original_language)
    .bind(&d.origin_country)
    .bind(d.release_year)
    .bind(d.content_rating)
    .bind(d.reading_direction)
    .bind(&d.metadata)
    .bind(search_text)
    .bind(actor)
    .bind(d.synopsis_untranslated)
    .bind(&d.share_title)
    .bind(&d.share_description)
    .bind(d.show_schedule)
    .fetch_one(db)
    .await
}

pub async fn set_publication<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    status: PublicationStatus,
    actor: Option<Uuid>,
) -> sqlx::Result<Work> {
    sqlx::query_as::<_, Work>(AssertSqlSafe(format!(
        "UPDATE works w SET publication_status = $2, updated_by = $3, updated_at = now(), \
           published_at = CASE WHEN $2 = 'published' THEN COALESCE(w.published_at, now()) ELSE w.published_at END \
         WHERE w.id = $1 RETURNING {WORK_COLUMNS}"
    )))
    .bind(id)
    .bind(status)
    .bind(actor)
    .fetch_one(db)
    .await
}

/// Sets or clears `deleted_at`.
pub async fn set_deleted<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    deleted: bool,
    actor: Option<Uuid>,
) -> sqlx::Result<Work> {
    sqlx::query_as::<_, Work>(AssertSqlSafe(format!(
        "UPDATE works w SET deleted_at = CASE WHEN $2 THEN now() ELSE NULL END, updated_by = $3, \
           updated_at = now() WHERE w.id = $1 RETURNING {WORK_COLUMNS}"
    )))
    .bind(id)
    .bind(deleted)
    .bind(actor)
    .fetch_one(db)
    .await
}

pub async fn set_cover<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    media: Option<Uuid>,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE works SET cover_media_id = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(media)
        .execute(db)
        .await
        .map(|_| ())
}

/// Physically removes a work (and, by cascade, its chapters and links).
pub async fn purge<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query("DELETE FROM works WHERE id = $1 AND deleted_at IS NOT NULL")
        .bind(id)
        .execute(db)
        .await
        .map(|r| r.rows_affected() > 0)
}

/// Replaces the genre/category/tag links of a work.
pub async fn set_terms(
    conn: &mut sqlx::PgConnection,
    work_id: Uuid,
    kind: domain::catalog::TaxonomyKind,
    ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM {} WHERE work_id = $1",
        kind.link_table()
    )))
    .bind(work_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO {} (work_id, {}) SELECT $1, unnest($2::uuid[]) ON CONFLICT DO NOTHING",
        kind.link_table(),
        kind.link_column()
    )))
    .bind(work_id)
    .bind(ids)
    .execute(&mut *conn)
    .await
    .map(|_| ())
}

/// Replaces the creators of a role, keeping the given order.
pub async fn set_creators(
    conn: &mut sqlx::PgConnection,
    work_id: Uuid,
    role: CreatorRole,
    ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM work_creators WHERE work_id = $1 AND role = $2")
        .bind(work_id)
        .bind(role)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO work_creators (work_id, creator_id, role, position) \
         SELECT $1, c, $2, (o - 1)::int FROM unnest($3::uuid[]) WITH ORDINALITY AS t(c, o) \
         ON CONFLICT DO NOTHING",
    )
    .bind(work_id)
    .bind(role)
    .bind(ids)
    .execute(&mut *conn)
    .await
    .map(|_| ())
}

/// IDs linked to a work, for audit snapshots.
pub async fn relation_ids<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
) -> sqlx::Result<serde_json::Value> {
    sqlx::query_scalar(
        "SELECT jsonb_build_object( \
           'genres', COALESCE((SELECT jsonb_agg(genre_id ORDER BY genre_id) FROM work_genres WHERE work_id = $1), '[]'), \
           'categories', COALESCE((SELECT jsonb_agg(category_id ORDER BY category_id) FROM work_categories WHERE work_id = $1), '[]'), \
           'tags', COALESCE((SELECT jsonb_agg(tag_id ORDER BY tag_id) FROM work_tags WHERE work_id = $1), '[]'), \
           'authors', COALESCE((SELECT jsonb_agg(creator_id ORDER BY position) FROM work_creators WHERE work_id = $1 AND role = 'author'), '[]'), \
           'artists', COALESCE((SELECT jsonb_agg(creator_id ORDER BY position) FROM work_creators WHERE work_id = $1 AND role = 'artist'), '[]'))",
    )
    .bind(work_id)
    .fetch_one(db)
    .await
}

/// Media referenced by a work (cover and chapter pages).
pub async fn media_ids<'e>(db: impl PgExecutor<'e>, work_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT cover_media_id FROM works WHERE id = $1 AND cover_media_id IS NOT NULL \
         UNION SELECT p.media_id FROM pages p JOIN chapters c ON c.id = p.chapter_id WHERE c.work_id = $1",
    )
    .bind(work_id)
    .fetch_all(db)
    .await
}

/// Marks media as deleted so a cleanup job can remove the stored objects.
pub async fn soft_delete_media<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query("UPDATE media SET deleted_at = now() WHERE id = ANY($1) AND deleted_at IS NULL")
        .bind(ids)
        .execute(db)
        .await
        .map(|_| ())
}
