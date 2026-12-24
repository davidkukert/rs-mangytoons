//! Plans, purchases, periods of access and chapters read first by subscribers.

use domain::{
    billing::{BillingSettings, CoinPackage, Order, OrderStatus, PaidChapters, Plan},
    notification::{NotificationKind, NotificationTopic},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

pub use super::coins::*;
use super::notifications::{enqueue_push, wanted};

const ORDER: &str = "o.id, o.user_id, o.plan_id, o.package_id, o.plan_name, o.days, o.coins, o.price_cents, o.status, o.is_renewal, \
    o.checkout_url, o.payment_ref, o.expires_at, o.checks, o.created_at, o.paid_at, o.refund_reason, o.refunded_at, \
    (o.coins = 0 OR COALESCE((SELECT sum(e.bought) FROM coin_entries e WHERE e.user_id = o.user_id), 0) >= o.coins) AS unspent";
const PLAN: &str = "id, name, days, price_cents, is_active, created_at";

// ----- settings and plans ---------------------------------------------------------

pub async fn settings<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<BillingSettings> {
    sqlx::query_as(
        "SELECT sales_enabled, donations_enabled, seller_name, seller_document, seller_address, seller_email FROM billing_settings",
    )
    .fetch_one(db)
    .await
}

pub async fn save_settings<'e>(db: impl PgExecutor<'e>, s: &BillingSettings) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_settings SET sales_enabled = $1, seller_name = $2, seller_document = $3, \
         seller_address = $4, seller_email = $5, donations_enabled = $6",
    )
    .bind(s.sales_enabled)
    .bind(&s.seller_name)
    .bind(&s.seller_document)
    .bind(&s.seller_address)
    .bind(&s.seller_email)
    .bind(s.donations_enabled)
    .execute(db)
    .await
    .map(|_| ())
}

/// Shortest first.
pub async fn plans<'e>(db: impl PgExecutor<'e>, all: bool) -> sqlx::Result<Vec<Plan>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {PLAN} FROM plans WHERE $1 OR is_active ORDER BY is_active DESC, days, price_cents, id"
    )))
    .bind(all)
    .fetch_all(db)
    .await
}

pub async fn plan<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Plan>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {PLAN} FROM plans WHERE id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Without an id, a new one. `None`: there is no such plan.
pub async fn save_plan<'e>(
    db: impl PgExecutor<'e>,
    id: Option<Uuid>,
    name: &str,
    days: i32,
    price_cents: i32,
    is_active: bool,
) -> sqlx::Result<Option<Plan>> {
    let sql = match id {
        Some(_) => {
            "UPDATE plans SET name = $2, days = $3, price_cents = $4, is_active = $5 WHERE id = $1"
        }
        None => {
            "INSERT INTO plans (id, name, days, price_cents, is_active) \
                 SELECT COALESCE($1, gen_random_uuid()), $2, $3, $4, $5"
        }
    };
    sqlx::query_as(AssertSqlSafe(format!("{sql} RETURNING {PLAN}")))
        .bind(id)
        .bind(name)
        .bind(days)
        .bind(price_cents)
        .bind(is_active)
        .fetch_optional(db)
        .await
}

// ----- access ----------------------------------------------------------------------

/// Until when the user reads what is for subscribers (`None`: not now).
pub async fn access_until<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
) -> sqlx::Result<Option<Timestamp>> {
    // periods follow each other: the last end counts, if one is on
    sqlx::query_scalar(
        "SELECT max(ends_at) FROM access_periods WHERE user_id = $1 AND ends_at > now() \
         HAVING bool_or(starts_at <= now())",
    )
    .bind(user)
    .fetch_optional(db)
    .await
    .map(Option::flatten)
}

/// Changes to the periods of one person wait for each other.
pub async fn lock_user(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE id = $1 FOR NO KEY UPDATE")
        .bind(user)
        .fetch_optional(conn)
        .await
        .map(|u| u.is_some())
}

/// Adds days after the ones the user has. Lock the user first.
pub async fn add_period(
    conn: &mut PgConnection,
    user: Uuid,
    days: i32,
    order: Option<Uuid>,
    granted_by: Option<Uuid>,
    note: &str,
) -> sqlx::Result<(Uuid, Timestamp)> {
    // now(): the start of the transaction, maybe before the end of a lock
    sqlx::query_as(
        "INSERT INTO access_periods (user_id, order_id, granted_by, note, starts_at, ends_at) \
         SELECT $1, $3, $4, $5, s.at, s.at + make_interval(days => $2) \
         FROM (SELECT GREATEST(clock_timestamp(), max(ends_at)) AS at FROM access_periods WHERE user_id = $1) s \
         RETURNING id, ends_at",
    )
    .bind(user)
    .bind(days)
    .bind(order)
    .bind(granted_by)
    .bind(note)
    .fetch_one(conn)
    .await
}

/// Ends a period now; the ones after it move up. Lock the user first.
pub async fn end_period(conn: &mut PgConnection, id: Uuid) -> sqlx::Result<bool> {
    let cut: Option<(Uuid, Timestamp, f64)> = sqlx::query_as(
        "SELECT user_id, ends_at, EXTRACT(EPOCH FROM ends_at - GREATEST(starts_at, clock_timestamp()))::float8 \
         FROM access_periods WHERE id = $1 AND ends_at > clock_timestamp()",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((user, end, unused)) = cut else {
        return Ok(false);
    };
    let gap = "make_interval(secs => $2)";
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE access_periods SET ends_at = ends_at - {gap}, warned_at = now() WHERE id = $1"
    )))
    .bind(id)
    .bind(unused)
    .execute(&mut *conn)
    .await?;
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE access_periods SET starts_at = starts_at - {gap}, ends_at = ends_at - {gap}, warned_at = NULL \
         WHERE user_id = $1 AND starts_at >= $3 AND id <> $4"
    )))
    .bind(user)
    .bind(unused)
    .bind(end)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(true)
}

pub async fn period_of_order<'e>(
    db: impl PgExecutor<'e>,
    order: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT id FROM access_periods WHERE order_id = $1")
        .bind(order)
        .fetch_optional(db)
        .await
}

/// A courtesy that is on or still to come.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Courtesy {
    pub id: Uuid,
    pub user_id: Uuid,
    pub username: String,
    pub note: String,
    pub granted_by: Option<String>,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
}

pub async fn courtesies<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<Courtesy>> {
    sqlx::query_as(
        "SELECT p.id, p.user_id, u.username, p.note, g.username AS granted_by, p.starts_at, p.ends_at \
         FROM access_periods p JOIN users u ON u.id = p.user_id LEFT JOIN users g ON g.id = p.granted_by \
         WHERE p.order_id IS NULL AND p.ends_at > now() ORDER BY p.ends_at, p.id LIMIT 200",
    )
    .fetch_all(db)
    .await
}

/// The person of a courtesy, to lock.
pub async fn courtesy_user<'e>(
    db: impl PgExecutor<'e>,
    period: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT user_id FROM access_periods WHERE id = $1 AND order_id IS NULL")
        .bind(period)
        .fetch_optional(db)
        .await
}

// ----- purchases -------------------------------------------------------------------

/// What a purchase is of.
#[derive(Debug, Clone, Copy)]
pub enum Item<'a> {
    Plan(&'a Plan),
    Coins(&'a CoinPackage),
}

impl Item<'_> {
    pub fn name(&self) -> &str {
        match self {
            Item::Plan(p) => &p.name,
            Item::Coins(c) => &c.name,
        }
    }
    /// Plan, package, days, coins and price.
    fn columns(&self) -> (Option<Uuid>, Option<Uuid>, i32, i32, i32) {
        match self {
            Item::Plan(p) => (Some(p.id), None, p.days, 0, p.price_cents),
            Item::Coins(c) => (None, Some(c.id), 0, c.coins, c.price_cents),
        }
    }
}

pub async fn insert_order<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    user: Uuid,
    item: Item<'_>,
    renewal: bool,
    terms: &str,
    expires_at: Timestamp,
) -> sqlx::Result<Order> {
    let (plan, package, days, coins, price) = item.columns();
    sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO orders AS o (id, user_id, plan_id, package_id, plan_name, days, coins, price_cents, is_renewal, terms_version, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING {ORDER}"
    )))
    .bind(id)
    .bind(user)
    .bind(plan)
    .bind(package)
    .bind(item.name())
    .bind(days)
    .bind(coins)
    .bind(price)
    .bind(renewal)
    .bind(terms)
    .bind(expires_at)
    .fetch_one(db)
    .await
}

pub async fn set_checkout<'e>(db: impl PgExecutor<'e>, id: Uuid, url: &str) -> sqlx::Result<Order> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE orders o SET checkout_url = $2 WHERE id = $1 RETURNING {ORDER}"
    )))
    .bind(id)
    .bind(url)
    .fetch_one(db)
    .await
}

/// One that never had a page to pay.
pub async fn delete_order<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM orders WHERE id = $1 AND checkout_url IS NULL")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

pub async fn order<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Order>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {ORDER} FROM orders o WHERE o.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn lock_order(conn: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Order>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {ORDER} FROM orders o WHERE o.id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(conn)
    .await
}

/// A page to pay the same thing that is still good for a while.
pub async fn reusable_order<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    item: Item<'_>,
) -> sqlx::Result<Option<Order>> {
    let (plan, package, days, coins, price) = item.columns();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {ORDER} FROM orders o WHERE o.user_id = $1 AND (o.plan_id = $2 OR o.package_id = $5) AND o.status = 'open' \
           AND o.price_cents = $3 AND o.days = $4 AND o.coins = $6 AND o.checkout_url IS NOT NULL \
           AND o.expires_at > now() + interval '15 minutes' ORDER BY o.created_at DESC LIMIT 1"
    )))
    .bind(user)
    .bind(plan)
    .bind(price)
    .bind(days)
    .bind(package)
    .bind(coins)
    .fetch_optional(db)
    .await
}

/// The latest purchases of the user, of coins or of access; the ones never
/// paid only while open.
pub async fn orders_of<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    coins: bool,
) -> sqlx::Result<Vec<Order>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {ORDER} FROM orders o WHERE o.user_id = $1 AND (o.coins > 0) = $2 AND o.checkout_url IS NOT NULL \
           AND o.status <> 'expired' ORDER BY o.created_at DESC, o.id DESC LIMIT 50"
    )))
    .bind(user)
    .bind(coins)
    .fetch_all(db)
    .await
}

pub async fn mark_paid<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    payment: &str,
) -> sqlx::Result<Order> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE orders o SET status = 'paid', payment_ref = $2, paid_at = now() WHERE id = $1 RETURNING {ORDER}"
    )))
    .bind(id)
    .bind(payment)
    .fetch_one(db)
    .await
}

pub async fn set_refund<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    status: OrderStatus,
    reason: Option<&str>,
) -> sqlx::Result<Order> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE orders o SET status = $2, refund_reason = COALESCE($3, refund_reason), checks = 0, \
           next_check_at = now() + interval '1 minute', \
           refunded_at = CASE WHEN $2 = 'refunded' THEN now() END WHERE id = $1 RETURNING {ORDER}"
    )))
    .bind(id)
    .bind(status)
    .bind(reason)
    .fetch_one(db)
    .await
}

/// Purchases to ask the provider about: unpaid or with a refund on its way.
/// The next time is set before, further and further apart, up to an hour.
pub async fn take_checks<'e>(db: impl PgExecutor<'e>, limit: i64) -> sqlx::Result<Vec<Order>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE orders o SET checks = o.checks + 1, \
           next_check_at = now() + LEAST(interval '1 minute' * power(2, LEAST(o.checks, 10)), interval '1 hour') \
         WHERE o.id IN (SELECT id FROM orders WHERE status IN ('open', 'refunding') AND next_check_at <= now() \
           ORDER BY next_check_at LIMIT $1 FOR UPDATE SKIP LOCKED) RETURNING {ORDER}"
    )))
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Nobody can pay it any more.
pub async fn expire<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE orders SET status = 'expired' WHERE id = $1 AND status = 'open' AND expires_at < now() - interval '1 hour'")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

// ----- renewal ---------------------------------------------------------------------

pub async fn renewal<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Option<Plan>> {
    sqlx::query_as(
        "SELECT p.id, p.name, p.days, p.price_cents, p.is_active, p.created_at \
         FROM renewals r JOIN plans p ON p.id = r.plan_id WHERE r.user_id = $1",
    )
    .bind(user)
    .fetch_optional(db)
    .await
}

pub async fn set_renewal<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    plan: Option<Uuid>,
) -> sqlx::Result<()> {
    let sql = match plan {
        Some(_) => {
            "INSERT INTO renewals (user_id, plan_id) VALUES ($1, $2) \
                    ON CONFLICT (user_id) DO UPDATE SET plan_id = EXCLUDED.plan_id"
        }
        None => "DELETE FROM renewals WHERE user_id = $1 AND $2::uuid IS NULL",
    };
    sqlx::query(sql)
        .bind(user)
        .bind(plan)
        .execute(db)
        .await
        .map(|_| ())
}

/// People whose access ends within `days` and were not told, with the end.
pub async fn ending<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
) -> sqlx::Result<Vec<(Uuid, Timestamp)>> {
    sqlx::query_as(
        "SELECT p.user_id, p.ends_at FROM access_periods p JOIN users u ON u.id = p.user_id \
         WHERE p.warned_at IS NULL AND p.ends_at > now() AND p.ends_at < now() + make_interval(days => $1) \
           AND u.status = 'active' AND u.deleted_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM access_periods q WHERE q.user_id = p.user_id AND q.ends_at > p.ends_at) \
         ORDER BY p.ends_at LIMIT 100",
    )
    .bind(days)
    .fetch_all(db)
    .await
}

/// Only one instance prepares the renewal of a person at a time, until the
/// transaction ends. `false`: another one is at it, or did it.
pub async fn claim_ending(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<bool> {
    let mine: bool = sqlx::query_scalar(
        "SELECT pg_try_advisory_xact_lock(hashtext('renewal'), hashtext($1::text))",
    )
    .bind(user)
    .fetch_one(&mut *conn)
    .await?;
    if !mine {
        return Ok(false);
    }
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM access_periods WHERE user_id = $1 AND warned_at IS NULL \
           AND ends_at = (SELECT max(ends_at) FROM access_periods WHERE user_id = $1))",
    )
    .bind(user)
    .fetch_one(conn)
    .await
}

/// Tells that the access is ending, once for each end. `false`: told already.
pub async fn warn_ending(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<bool> {
    let marked = sqlx::query(
        "UPDATE access_periods SET warned_at = now() WHERE warned_at IS NULL AND user_id = $1 \
           AND ends_at = (SELECT max(ends_at) FROM access_periods WHERE user_id = $1)",
    )
    .bind(user)
    .execute(&mut *conn)
    .await?;
    if marked.rows_affected() == 0 {
        return Ok(false);
    }
    let topic = NotificationTopic::AccessEnding;
    let (bell, any) = wanted("u.id", topic);
    let push = enqueue_push(topic);
    sqlx::query(AssertSqlSafe(format!(
        "WITH n AS (INSERT INTO user_notices (user_id, kind, in_bell) \
         SELECT u.id, $2, {bell} FROM users u WHERE u.id = $1 AND {any} RETURNING id, user_id) {push}"
    )))
    .bind(user)
    .bind(NotificationKind::AccessEnding)
    .execute(conn)
    .await?;
    Ok(true)
}

// ----- chapters for subscribers first ------------------------------------------------

/// How new chapters of the work are sold (`None`: they are free).
pub async fn paid_chapters<'e>(
    db: impl PgExecutor<'e>,
    work: Uuid,
) -> sqlx::Result<Option<PaidChapters>> {
    sqlx::query_as("SELECT days, coins FROM early_access WHERE work_id = $1")
        .bind(work)
        .fetch_optional(db)
        .await
}

/// `None` turns it off and frees the chapters that were waiting. Another
/// number of days is for the next chapters; another price is for all.
pub async fn set_paid_chapters(
    conn: &mut PgConnection,
    work: Uuid,
    paid: Option<PaidChapters>,
    by: Uuid,
) -> sqlx::Result<()> {
    if let Some(p) = paid {
        return sqlx::query(
            "INSERT INTO early_access (work_id, days, coins, authorized_by) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (work_id) DO UPDATE SET days = EXCLUDED.days, coins = EXCLUDED.coins, \
               authorized_by = EXCLUDED.authorized_by, authorized_at = now()",
        )
        .bind(work)
        .bind(p.days)
        .bind(p.coins)
        .bind(by)
        .execute(conn)
        .await
        .map(|_| ());
    }
    sqlx::query("DELETE FROM early_access WHERE work_id = $1")
        .bind(work)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "UPDATE chapters SET free_at = NULL, held = false WHERE work_id = $1 AND (held OR free_at > now())",
    )
    .bind(work)
    .execute(conn)
    .await
    .map(|_| ())
}

/// Until when the chapter is paid (`None`: no date), if it is.
pub type Hold = Option<Option<Timestamp>>;

/// On the first publication, while sales are on.
pub async fn hold_chapter<'e>(db: impl PgExecutor<'e>, chapter: Uuid) -> sqlx::Result<Hold> {
    sqlx::query_scalar(
        "UPDATE chapters c SET free_at = now() + make_interval(days => e.days), held = e.days IS NULL \
         FROM early_access e, billing_settings s \
         WHERE c.id = $1 AND e.work_id = c.work_id AND s.sales_enabled RETURNING c.free_at",
    )
    .bind(chapter)
    .fetch_optional(db)
    .await
}

/// Makes published chapters of the work paid, as the new ones are. Whoever
/// had started one goes on reading it. Returns the ones that changed.
pub async fn hold_published(
    conn: &mut PgConnection,
    work: Uuid,
    chapters: &[Uuid],
) -> sqlx::Result<Vec<Uuid>> {
    let held: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE chapters c SET free_at = now() + make_interval(days => e.days), held = e.days IS NULL \
         FROM early_access e, billing_settings s \
         WHERE c.id = ANY($2) AND c.work_id = $1 AND e.work_id = c.work_id AND s.sales_enabled \
           AND c.publication_status = 'published' AND c.deleted_at IS NULL \
           AND NOT c.held AND (c.free_at IS NULL OR c.free_at <= now()) RETURNING c.id",
    )
    .bind(work)
    .bind(chapters)
    .fetch_all(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO chapter_unlocks (user_id, chapter_id) \
         SELECT user_id, chapter_id FROM reading_history WHERE chapter_id = ANY($1) ON CONFLICT DO NOTHING",
    )
    .bind(&held)
    .execute(conn)
    .await?;
    Ok(held)
}

/// Everyone can read it from now on.
pub async fn free_chapter<'e>(db: impl PgExecutor<'e>, chapter: Uuid) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE chapters SET free_at = NULL, held = false WHERE id = $1 AND (held OR free_at > now())",
    )
    .bind(chapter)
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
}

// ----- the panel ---------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Totals {
    /// People reading as subscribers now, and how many of them by courtesy only.
    pub subscribers: i64,
    pub courtesies: i64,
    pub renewing: i64,
    /// Last 30 days.
    pub sales: i64,
    pub received_cents: i64,
    pub refunded_cents: i64,
    /// Refunds the provider has not done yet.
    pub refunding: i64,
    /// Coins in the wallets now, still to be used.
    pub coins: i64,
    /// Coins used in the last 30 days.
    pub coins_used: i64,
}

pub async fn totals<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Totals> {
    sqlx::query_as(
        "WITH a AS (SELECT user_id, bool_or(order_id IS NOT NULL) AS paid FROM access_periods \
           WHERE ends_at > now() GROUP BY user_id HAVING bool_or(starts_at <= now())), \
         o AS (SELECT * FROM orders WHERE paid_at > now() - interval '30 days') \
         SELECT (SELECT count(*) FROM a) AS subscribers, (SELECT count(*) FROM a WHERE NOT paid) AS courtesies, \
           (SELECT count(*) FROM renewals JOIN a USING (user_id)) AS renewing, \
           (SELECT count(*) FROM o) AS sales, \
           (SELECT COALESCE(sum(price_cents), 0)::int8 FROM o) AS received_cents, \
           (SELECT COALESCE(sum(price_cents), 0)::int8 FROM orders \
             WHERE refunded_at > now() - interval '30 days') AS refunded_cents, \
           (SELECT count(*) FROM orders WHERE status = 'refunding') AS refunding, \
           (SELECT COALESCE(sum(bought + given), 0)::int8 FROM coin_entries) AS coins, \
           (SELECT COALESCE(-sum(bought + given), 0)::int8 FROM coin_entries \
             WHERE kind = 'unlock' AND created_at > now() - interval '30 days') AS coins_used",
    )
    .fetch_one(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Sale {
    #[sqlx(flatten)]
    pub order: Order,
    /// `None`: the account is gone.
    pub username: Option<String>,
}

const SALES: &str = "FROM orders o LEFT JOIN users u ON u.id = o.user_id \
    WHERE o.paid_at IS NOT NULL AND ($1::text IS NULL OR o.status = $1) \
      AND ($2 = '' OR lower(u.username) = lower($2) OR o.payment_ref = $2)";

/// What was paid, the latest first.
pub async fn sales<'e>(
    db: impl PgExecutor<'e>,
    status: Option<OrderStatus>,
    search: &str,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Sale>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {ORDER}, u.username {SALES} \
           AND ($3::timestamptz IS NULL OR (o.created_at, o.id) < ($3, $4)) \
         ORDER BY o.created_at DESC, o.id DESC LIMIT $5"
    )))
    .bind(status.map(|s| s.as_str()))
    .bind(search)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn sale_count<'e>(
    db: impl PgExecutor<'e>,
    status: Option<OrderStatus>,
    search: &str,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) {SALES}")))
        .bind(status.map(|s| s.as_str()))
        .bind(search)
        .fetch_one(db)
        .await
}
