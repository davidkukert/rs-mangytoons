use domain::{
    ads::{Ad, AdCategory},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

const COLUMNS: &str = "id, advertiser, category, alt_text, link_url, image_id, mobile_image_id, \
     positions, genre_ids, weight, is_paused, starts_at, ends_at";

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    advertiser: String,
    category: String,
    alt_text: String,
    link_url: String,
    image_id: Uuid,
    mobile_image_id: Option<Uuid>,
    positions: Vec<String>,
    genre_ids: Vec<Uuid>,
    weight: i32,
    is_paused: bool,
    starts_at: Timestamp,
    ends_at: Option<Timestamp>,
}

impl From<Row> for Ad {
    fn from(r: Row) -> Self {
        Self {
            id: r.id,
            advertiser: r.advertiser,
            // one this version doesn't know
            category: r.category.parse().unwrap_or(AdCategory::Other),
            alt_text: r.alt_text,
            link_url: r.link_url,
            image_id: r.image_id,
            mobile_image_id: r.mobile_image_id,
            positions: r.positions.iter().filter_map(|p| p.parse().ok()).collect(),
            genre_ids: r.genre_ids,
            weight: r.weight,
            is_paused: r.is_paused,
            starts_at: r.starts_at,
            ends_at: r.ends_at,
        }
    }
}

/// One change at a time, so the limit holds and images aren't left behind.
pub async fn lock(conn: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('ads'))")
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn all<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<Ad>> {
    let rows = sqlx::query_as::<_, Row>(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM ads ORDER BY created_at DESC, id DESC"
    )))
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn find<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Ad>> {
    let row = sqlx::query_as::<_, Row>(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM ads WHERE id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(Into::into))
}

pub async fn count<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM ads")
        .fetch_one(db)
        .await
}

pub async fn upsert<'e>(db: impl PgExecutor<'e>, a: &Ad) -> sqlx::Result<()> {
    let positions: Vec<&str> = a.positions.iter().map(|p| p.as_str()).collect();
    sqlx::query(
        "INSERT INTO ads (id, advertiser, category, alt_text, link_url, image_id, \
           mobile_image_id, positions, genre_ids, weight, is_paused, starts_at, ends_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) \
         ON CONFLICT (id) DO UPDATE SET advertiser = EXCLUDED.advertiser, \
           category = EXCLUDED.category, alt_text = EXCLUDED.alt_text, \
           link_url = EXCLUDED.link_url, image_id = EXCLUDED.image_id, \
           mobile_image_id = EXCLUDED.mobile_image_id, positions = EXCLUDED.positions, \
           genre_ids = EXCLUDED.genre_ids, weight = EXCLUDED.weight, \
           is_paused = EXCLUDED.is_paused, starts_at = EXCLUDED.starts_at, \
           ends_at = EXCLUDED.ends_at, updated_at = now()",
    )
    .bind(a.id)
    .bind(&a.advertiser)
    .bind(a.category)
    .bind(&a.alt_text)
    .bind(&a.link_url)
    .bind(a.image_id)
    .bind(a.mobile_image_id)
    .bind(positions)
    .bind(&a.genre_ids)
    .bind(a.weight)
    .bind(a.is_paused)
    .bind(a.starts_at)
    .bind(a.ends_at)
    .execute(db)
    .await
    .map(|_| ())
}

pub async fn delete<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM ads WHERE id = $1")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

/// Whether ads show at all.
pub async fn enabled<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT is_enabled FROM ad_settings")
        .fetch_one(db)
        .await
}

/// Whether something changed.
pub async fn set_enabled<'e>(db: impl PgExecutor<'e>, enabled: bool) -> sqlx::Result<bool> {
    let r = sqlx::query("UPDATE ad_settings SET is_enabled = $1 WHERE is_enabled <> $1")
        .bind(enabled)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

/// How many of these genres exist.
pub async fn count_genres<'e>(db: impl PgExecutor<'e>, ids: &[Uuid]) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM genres WHERE id = ANY($1)")
        .bind(ids)
        .fetch_one(db)
        .await
}
