use domain::{
    ads::{Ad, AdCategory, AdNetwork, AdPlace, AdPosition, AdSource, Adsterra, BannerPlace},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

use super::showcase::PUBLIC_WORK;

const COLUMNS: &str = "id, advertiser, category, alt_text, link_url, image_id, mobile_image_id, \
     positions, genre_ids, weight, is_paused, starts_at, ends_at, \
     (SELECT coalesce(sum(d.views), 0)::bigint FROM ad_days d WHERE d.ad_id = ads.id) AS views, \
     (SELECT coalesce(sum(d.clicks), 0)::bigint FROM ad_days d WHERE d.ad_id = ads.id) AS clicks";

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
    views: i64,
    clicks: i64,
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
            views: r.views,
            clicks: r.clicks,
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

/// One of the ads for a place, the heavier the more often. Nothing about who
/// is looking goes in: only the place and the genres of the work.
pub async fn pick<'e>(
    db: impl PgExecutor<'e>,
    position: AdPosition,
    work_slug: Option<&str>,
) -> sqlx::Result<Option<Ad>> {
    let row = sqlx::query_as::<_, Row>(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM ads WHERE (SELECT is_enabled FROM ad_settings) AND NOT is_paused \
           AND starts_at <= now() AND (ends_at IS NULL OR ends_at > now()) \
           AND $1 = ANY(positions) \
           AND (genre_ids = '{{}}' OR $1 NOT IN ('work', 'chapter_end') OR EXISTS ( \
             SELECT 1 FROM works w JOIN work_genres g ON g.work_id = w.id \
             WHERE w.slug = $2 AND {PUBLIC_WORK} AND g.genre_id = ANY(ads.genre_ids))) \
         ORDER BY -ln(1 - random()) / weight LIMIT 1"
    )))
    .bind(position)
    .bind(work_slug)
    .fetch_optional(db)
    .await?;
    Ok(row.map(Into::into))
}

/// Adds to the sums of today. An ad that isn't there, or not in that place, is
/// ignored.
pub async fn count_event<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    position: AdPosition,
    click: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO ad_days (ad_id, day, position, views, clicks) \
         SELECT id, (now() AT TIME ZONE 'America/Sao_Paulo')::date, $2, \
           CASE WHEN $3 THEN 0 ELSE 1 END, CASE WHEN $3 THEN 1 ELSE 0 END \
         FROM ads WHERE id = $1 AND $2 = ANY(positions) \
         ON CONFLICT (ad_id, day, position) DO UPDATE SET \
           views = ad_days.views + EXCLUDED.views, clicks = ad_days.clicks + EXCLUDED.clicks",
    )
    .bind(id)
    .bind(position)
    .bind(click)
    .execute(db)
    .await
    .map(|_| ())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AdDay {
    pub day: chrono::NaiveDate,
    pub position: AdPosition,
    pub views: i64,
    pub clicks: i64,
}

/// The last `days` days, oldest first; days without anything are left out.
pub async fn days<'e>(db: impl PgExecutor<'e>, id: Uuid, days: i32) -> sqlx::Result<Vec<AdDay>> {
    sqlx::query_as(
        "SELECT day, position, views, clicks FROM ad_days \
         WHERE ad_id = $1 AND day > (now() AT TIME ZONE 'America/Sao_Paulo')::date - $2 \
         ORDER BY day, position",
    )
    .bind(id)
    .bind(days)
    .fetch_all(db)
    .await
}

pub async fn network(conn: &mut PgConnection) -> sqlx::Result<AdNetwork> {
    let (enabled, client) =
        sqlx::query_as("SELECT network_enabled, network_client FROM ad_settings")
            .fetch_one(&mut *conn)
            .await?;
    let rows: Vec<(String, String, Option<String>)> =
        sqlx::query_as("SELECT position, source, slot FROM ad_places")
            .fetch_all(conn)
            .await?;
    let places = AdPosition::ALL
        .iter()
        .map(|p| {
            let row = rows.iter().find(|(name, ..)| name == p.as_str());
            AdPlace {
                position: *p,
                source: row
                    .and_then(|(_, s, _)| s.parse().ok())
                    .unwrap_or(AdSource::Own),
                slot: row.and_then(|(.., slot)| slot.clone()),
            }
        })
        .collect();
    Ok(AdNetwork {
        enabled,
        client,
        places,
    })
}

pub async fn set_network(conn: &mut PgConnection, n: &AdNetwork) -> sqlx::Result<()> {
    sqlx::query("UPDATE ad_settings SET network_enabled = $1, network_client = $2")
        .bind(n.enabled)
        .bind(&n.client)
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM ad_places")
        .execute(&mut *conn)
        .await?;
    for p in &n.places {
        sqlx::query("INSERT INTO ad_places (position, source, slot) VALUES ($1, $2, $3)")
            .bind(p.position)
            .bind(p.source)
            .bind(&p.slot)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// The network's ad for a place: what it has, the account and the ad unit.
/// Nothing with ads or the network off. On a page of a work, only when the
/// work is for everyone.
pub async fn network_unit<'e>(
    db: impl PgExecutor<'e>,
    position: AdPosition,
    work_slug: Option<&str>,
) -> sqlx::Result<Option<(AdSource, String, String)>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT p.source, s.network_client, p.slot FROM ad_places p, ad_settings s \
         WHERE p.position = $1 AND p.source <> 'own' AND p.slot IS NOT NULL \
           AND s.is_enabled AND s.network_enabled AND s.network_client IS NOT NULL \
           AND ($1 <> 'work' OR EXISTS (SELECT 1 FROM works w \
                WHERE w.slug = $2 AND {PUBLIC_WORK} AND w.content_rating = 'safe'))"
    )))
    .bind(position)
    .bind(work_slug)
    .fetch_optional(db)
    .await
}

/// Position, source, key for phones, whether it is tall, key for wide screens.
type PlaceRow = (AdPosition, AdSource, Option<String>, bool, Option<String>);

pub async fn adsterra(conn: &mut PgConnection) -> sqlx::Result<Adsterra> {
    let (site, app) = sqlx::query_as("SELECT adsterra_site, adsterra_app FROM ad_settings")
        .fetch_one(&mut *conn)
        .await?;
    let rows: Vec<PlaceRow> = sqlx::query_as(
        "SELECT position, source, phone_key, phone_tall, wide_key FROM adsterra_places",
    )
    .fetch_all(conn)
    .await?;
    let places = AdPosition::ALL
        .iter()
        .map(|p| match rows.iter().find(|r| r.0 == *p) {
            Some((position, source, phone, tall, wide)) => BannerPlace {
                position: *position,
                source: *source,
                phone_key: phone.clone(),
                phone_tall: *tall,
                wide_key: wide.clone(),
            },
            None => BannerPlace {
                position: *p,
                source: AdSource::Own,
                phone_key: None,
                phone_tall: false,
                wide_key: None,
            },
        })
        .collect();
    Ok(Adsterra { site, app, places })
}

pub async fn set_adsterra(conn: &mut PgConnection, n: &Adsterra) -> sqlx::Result<()> {
    sqlx::query("UPDATE ad_settings SET adsterra_site = $1, adsterra_app = $2")
        .bind(n.site)
        .bind(n.app)
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM adsterra_places")
        .execute(&mut *conn)
        .await?;
    for p in &n.places {
        sqlx::query(
            "INSERT INTO adsterra_places (position, source, phone_key, phone_tall, wide_key) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(p.position)
        .bind(p.source)
        .bind(&p.phone_key)
        .bind(p.phone_tall)
        .bind(&p.wide_key)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// The banners of a place: what it has, the key for phones, whether that one is
/// tall, and the key for wide screens. By a work, only when it is for everyone.
pub async fn banner<'e>(
    db: impl PgExecutor<'e>,
    position: AdPosition,
    work_slug: Option<&str>,
    app: bool,
) -> sqlx::Result<Option<(AdSource, String, bool, Option<String>)>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT p.source, p.phone_key, p.phone_tall, p.wide_key FROM adsterra_places p, ad_settings s \
         WHERE p.position = $1 AND p.source <> 'own' AND p.phone_key IS NOT NULL AND s.is_enabled \
           AND CASE WHEN $3 THEN s.adsterra_app ELSE s.adsterra_site AND NOT s.network_enabled END \
           AND ($1 NOT IN ('work', 'chapter_end') OR EXISTS (SELECT 1 FROM works w \
                WHERE w.slug = $2 AND {PUBLIC_WORK} AND w.content_rating = 'safe'))"
    )))
    .bind(position)
    .bind(work_slug)
    .bind(app)
    .fetch_optional(db)
    .await
}
