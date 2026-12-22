use std::collections::HashMap;

use domain::{
    catalog::Work,
    showcase::{Announcement, Collection},
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

use super::works::WORK_COLUMNS;

const COLLECTION_COLUMNS: &str =
    "c.id, c.slug, c.title, c.description, c.is_published, c.credit_user_id, c.created_at, c.updated_at";
const ANNOUNCEMENT_COLUMNS: &str =
    "id, message, tone, link_url, link_label, starts_at, ends_at, created_at, updated_at";
/// Works any reader may open.
pub(super) const PUBLIC_WORK: &str = "w.deleted_at IS NULL AND w.publication_status = 'published'";

/// Changes to the showcase run one at a time (until the transaction ends), so
/// positions and limits hold with several people editing.
pub async fn lock(conn: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('showcase'))")
        .execute(conn)
        .await
        .map(|_| ())
}

// ----- highlights --------------------------------------------------------------

/// Chosen highlights in order; `public_only` leaves out what readers can't open.
pub async fn featured<'e>(
    db: impl PgExecutor<'e>,
    public_only: bool,
    limit: i64,
) -> sqlx::Result<Vec<Work>> {
    sqlx::query_as::<_, Work>(AssertSqlSafe(format!(
        "SELECT {WORK_COLUMNS} FROM featured_works f JOIN works w ON w.id = f.work_id \
         WHERE w.deleted_at IS NULL AND (NOT $1 OR {PUBLIC_WORK}) \
         ORDER BY f.position LIMIT $2"
    )))
    .bind(public_only)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn set_featured(conn: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM featured_works")
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO featured_works (work_id, position) \
         SELECT id, o::int FROM unnest($1::uuid[]) WITH ORDINALITY AS t(id, o)",
    )
    .bind(ids)
    .execute(conn)
    .await
    .map(|_| ())
}

/// How many of these works exist and are not deleted.
pub async fn count_live_works<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM works WHERE id = ANY($1) AND deleted_at IS NULL")
        .bind(ids)
        .fetch_one(db)
        .await
}

// ----- collections -------------------------------------------------------------

/// Collections in order; `public_only`: published ones with something to read.
pub async fn collections<'e>(
    db: impl PgExecutor<'e>,
    public_only: bool,
    work: Option<Uuid>,
    limit: i64,
) -> sqlx::Result<Vec<Collection>> {
    sqlx::query_as::<_, Collection>(AssertSqlSafe(format!(
        "SELECT {COLLECTION_COLUMNS} FROM collections c \
         WHERE (NOT $1 OR (c.is_published AND EXISTS (SELECT 1 FROM collection_works cw \
           JOIN works w ON w.id = cw.work_id WHERE cw.collection_id = c.id AND {PUBLIC_WORK}))) \
           AND ($2::uuid IS NULL OR EXISTS (SELECT 1 FROM collection_works x WHERE x.collection_id = c.id AND x.work_id = $2)) \
         ORDER BY c.position, c.id LIMIT $3"
    )))
    .bind(public_only)
    .bind(work)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn find_collection<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> sqlx::Result<Option<Collection>> {
    sqlx::query_as::<_, Collection>(AssertSqlSafe(format!(
        "SELECT {COLLECTION_COLUMNS} FROM collections c WHERE c.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn find_collection_by_slug<'e>(
    db: impl PgExecutor<'e>,
    slug: &str,
) -> sqlx::Result<Option<Collection>> {
    sqlx::query_as::<_, Collection>(AssertSqlSafe(format!(
        "SELECT {COLLECTION_COLUMNS} FROM collections c WHERE c.slug = $1"
    )))
    .bind(slug)
    .fetch_optional(db)
    .await
}

pub async fn count_collections<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM collections")
        .fetch_one(db)
        .await
}

/// Inserts (after the others) or updates a collection.
/// The credit is only written with a new collection.
pub async fn upsert_collection<'e>(
    db: impl PgExecutor<'e>,
    c: &Collection,
) -> sqlx::Result<Collection> {
    sqlx::query_as::<_, Collection>(AssertSqlSafe(format!(
        "INSERT INTO collections AS c (id, slug, title, description, is_published, credit_user_id, position) \
         VALUES ($1, $2, $3, $4, $5, $6, (SELECT COALESCE(max(position), 0) + 1 FROM collections)) \
         ON CONFLICT (id) DO UPDATE SET slug = EXCLUDED.slug, title = EXCLUDED.title, \
           description = EXCLUDED.description, is_published = EXCLUDED.is_published, updated_at = now() \
         RETURNING {COLLECTION_COLUMNS}"
    )))
    .bind(c.id)
    .bind(&c.slug)
    .bind(&c.title)
    .bind(&c.description)
    .bind(c.is_published)
    .bind(c.credit_user_id)
    .fetch_one(db)
    .await
}

pub async fn delete_collection<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> sqlx::Result<Option<Collection>> {
    sqlx::query_as::<_, Collection>(AssertSqlSafe(format!(
        "DELETE FROM collections c WHERE c.id = $1 RETURNING {COLLECTION_COLUMNS}"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// The listed collections come first, in this order; the others keep theirs.
pub async fn order_collections<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE collections c SET position = n.position FROM ( \
           SELECT id, row_number() OVER (ORDER BY array_position($1::uuid[], id) NULLS LAST, position, id) AS position \
           FROM collections) n WHERE n.id = c.id",
    )
    .bind(ids)
    .execute(db)
    .await
    .map(|_| ())
}

pub async fn collection_work_ids<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT work_id FROM collection_works WHERE collection_id = $1 ORDER BY position",
    )
    .bind(id)
    .fetch_all(db)
    .await
}

pub async fn set_collection_works(
    conn: &mut PgConnection,
    id: Uuid,
    works: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM collection_works WHERE collection_id = $1")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO collection_works (collection_id, work_id, position) \
         SELECT $1, w, o::int FROM unnest($2::uuid[]) WITH ORDINALITY AS t(w, o)",
    )
    .bind(id)
    .bind(works)
    .execute(conn)
    .await
    .map(|_| ())
}

/// The first `limit` works of each collection, in order.
pub async fn works_of<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
    public_only: bool,
    limit: i64,
) -> sqlx::Result<HashMap<Uuid, Vec<Work>>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        collection_id: Uuid,
        #[sqlx(flatten)]
        work: Work,
    }
    let rows = sqlx::query_as::<_, Row>(AssertSqlSafe(format!(
        "SELECT x.collection_id, {WORK_COLUMNS} FROM ( \
           SELECT cw.collection_id, cw.work_id, \
             row_number() OVER (PARTITION BY cw.collection_id ORDER BY cw.position) AS n \
           FROM collection_works cw JOIN works w ON w.id = cw.work_id \
           WHERE cw.collection_id = ANY($1) AND w.deleted_at IS NULL AND (NOT $2 OR {PUBLIC_WORK}) \
         ) x JOIN works w ON w.id = x.work_id WHERE x.n <= $3 ORDER BY x.collection_id, x.n"
    )))
    .bind(ids)
    .bind(public_only)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<Work>> = HashMap::new();
    for r in rows {
        out.entry(r.collection_id).or_default().push(r.work);
    }
    Ok(out)
}

pub async fn work_counts<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
    public_only: bool,
) -> sqlx::Result<HashMap<Uuid, i64>> {
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT cw.collection_id, count(*) FROM collection_works cw JOIN works w ON w.id = cw.work_id \
         WHERE cw.collection_id = ANY($1) AND w.deleted_at IS NULL AND (NOT $2 OR {PUBLIC_WORK}) \
         GROUP BY cw.collection_id"
    )))
    .bind(ids)
    .bind(public_only)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

// ----- notices -------------------------------------------------------------------

/// Most recent start first; `active_only`: the ones readers see now.
pub async fn announcements<'e>(
    db: impl PgExecutor<'e>,
    active_only: bool,
) -> sqlx::Result<Vec<Announcement>> {
    sqlx::query_as::<_, Announcement>(AssertSqlSafe(format!(
        "SELECT {ANNOUNCEMENT_COLUMNS} FROM announcements \
         WHERE NOT $1 OR (starts_at <= now() AND (ends_at IS NULL OR ends_at > now())) \
         ORDER BY starts_at DESC, id DESC"
    )))
    .bind(active_only)
    .fetch_all(db)
    .await
}

pub async fn find_announcement<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> sqlx::Result<Option<Announcement>> {
    sqlx::query_as::<_, Announcement>(AssertSqlSafe(format!(
        "SELECT {ANNOUNCEMENT_COLUMNS} FROM announcements WHERE id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn count_announcements<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM announcements")
        .fetch_one(db)
        .await
}

pub async fn upsert_announcement<'e>(
    db: impl PgExecutor<'e>,
    a: &Announcement,
) -> sqlx::Result<Announcement> {
    sqlx::query_as::<_, Announcement>(AssertSqlSafe(format!(
        "INSERT INTO announcements (id, message, tone, link_url, link_label, starts_at, ends_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (id) DO UPDATE SET message = EXCLUDED.message, tone = EXCLUDED.tone, \
           link_url = EXCLUDED.link_url, link_label = EXCLUDED.link_label, \
           starts_at = EXCLUDED.starts_at, ends_at = EXCLUDED.ends_at, updated_at = now() \
         RETURNING {ANNOUNCEMENT_COLUMNS}"
    )))
    .bind(a.id)
    .bind(&a.message)
    .bind(a.tone)
    .bind(&a.link_url)
    .bind(&a.link_label)
    .bind(a.starts_at)
    .bind(a.ends_at)
    .fetch_one(db)
    .await
}

pub async fn delete_announcement<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> sqlx::Result<Option<Announcement>> {
    sqlx::query_as::<_, Announcement>(AssertSqlSafe(format!(
        "DELETE FROM announcements WHERE id = $1 RETURNING {ANNOUNCEMENT_COLUMNS}"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}
