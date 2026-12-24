//! Packages of coins, what each person has, and the chapters opened with them.

use domain::{
    billing::{Balance, CoinEntryKind, CoinPackage},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

const PACKAGE: &str = "id, name, coins, price_cents, is_active, created_at";

/// Smallest first.
pub async fn packages<'e>(db: impl PgExecutor<'e>, all: bool) -> sqlx::Result<Vec<CoinPackage>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {PACKAGE} FROM coin_packages WHERE $1 OR is_active ORDER BY is_active DESC, coins, price_cents, id"
    )))
    .bind(all)
    .fetch_all(db)
    .await
}

/// Without an id, a new one. `None`: there is no such package.
pub async fn save_package<'e>(
    db: impl PgExecutor<'e>,
    id: Option<Uuid>,
    name: &str,
    coins: i32,
    price_cents: i32,
    is_active: bool,
) -> sqlx::Result<Option<CoinPackage>> {
    let sql = match id {
        Some(_) => {
            "UPDATE coin_packages SET name = $2, coins = $3, price_cents = $4, is_active = $5 WHERE id = $1"
        }
        None => {
            "INSERT INTO coin_packages (id, name, coins, price_cents, is_active) \
                 SELECT COALESCE($1, gen_random_uuid()), $2, $3, $4, $5"
        }
    };
    sqlx::query_as(AssertSqlSafe(format!("{sql} RETURNING {PACKAGE}")))
        .bind(id)
        .bind(name)
        .bind(coins)
        .bind(price_cents)
        .bind(is_active)
        .fetch_optional(db)
        .await
}

// ----- wallet ----------------------------------------------------------------------

/// To spend, lock the user first (`billing::lock_user`).
pub async fn balance<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Balance> {
    sqlx::query_as(
        "SELECT COALESCE(sum(bought), 0)::int8 AS bought, COALESCE(sum(given), 0)::int8 AS given \
         FROM coin_entries WHERE user_id = $1",
    )
    .bind(user)
    .fetch_one(db)
    .await
}

#[derive(Debug, Clone, Default)]
pub struct NewEntry<'a> {
    pub bought: i32,
    pub given: i32,
    pub order: Option<Uuid>,
    pub chapter: Option<Uuid>,
    pub made_by: Option<Uuid>,
    pub note: &'a str,
}

/// `false`: this purchase already came in, or already went back.
pub async fn add_entry<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    kind: CoinEntryKind,
    e: NewEntry<'_>,
) -> sqlx::Result<bool> {
    sqlx::query(
        "INSERT INTO coin_entries (user_id, kind, bought, given, order_id, chapter_id, made_by, note) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         ON CONFLICT (order_id, kind) WHERE order_id IS NOT NULL DO NOTHING",
    )
    .bind(user)
    .bind(kind)
    .bind(e.bought)
    .bind(e.given)
    .bind(e.order)
    .bind(e.chapter)
    .bind(e.made_by)
    .bind(e.note)
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
}

/// A line of the statement, with the chapter it is about.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CoinEntry {
    pub id: Uuid,
    pub kind: CoinEntryKind,
    /// Bought and given together.
    pub coins: i32,
    pub note: String,
    pub created_at: Timestamp,
    pub item: Option<String>,
    pub chapter_id: Option<Uuid>,
    pub chapter_number: Option<f64>,
    pub work_title: Option<String>,
    pub made_by: Option<String>,
}

/// The latest first.
pub async fn entries<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<CoinEntry>> {
    sqlx::query_as(
        "SELECT e.id, e.kind, e.bought + e.given AS coins, e.note, e.created_at, o.plan_name AS item, \
           c.id AS chapter_id, c.number AS chapter_number, w.title AS work_title, m.username AS made_by \
         FROM coin_entries e LEFT JOIN orders o ON o.id = e.order_id \
           LEFT JOIN chapters c ON c.id = e.chapter_id LEFT JOIN works w ON w.id = c.work_id \
           LEFT JOIN users m ON m.id = e.made_by \
         WHERE e.user_id = $1 AND ($2::timestamptz IS NULL OR (e.created_at, e.id) < ($2, $3)) \
         ORDER BY e.created_at DESC, e.id DESC LIMIT $4",
    )
    .bind(user)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn entry_count<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM coin_entries WHERE user_id = $1")
        .bind(user)
        .fetch_one(db)
        .await
}

// ----- chapters opened ---------------------------------------------------------------

/// The ones of these the user opened.
pub async fn unlocked<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    chapters: &[Uuid],
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT chapter_id FROM chapter_unlocks WHERE user_id = $1 AND chapter_id = ANY($2)",
    )
    .bind(user)
    .bind(chapters)
    .fetch_all(db)
    .await
}

/// What opening a chapter of each work costs, for the ones that sell it.
pub async fn coin_prices<'e>(
    db: impl PgExecutor<'e>,
    works: &[Uuid],
) -> sqlx::Result<Vec<(Uuid, i32)>> {
    sqlx::query_as(
        "SELECT work_id, coins FROM early_access WHERE work_id = ANY($1) AND coins IS NOT NULL",
    )
    .bind(works)
    .fetch_all(db)
    .await
}

/// The price of a chapter that can be opened now. It is not removed nor freed
/// before the transaction ends.
pub async fn price_to_open(conn: &mut PgConnection, chapter: Uuid) -> sqlx::Result<Option<i32>> {
    sqlx::query_scalar(
        "SELECT e.coins FROM chapters c JOIN works w ON w.id = c.work_id JOIN early_access e ON e.work_id = c.work_id \
         WHERE c.id = $1 AND e.coins IS NOT NULL AND (c.held OR c.free_at > now()) \
           AND c.deleted_at IS NULL AND c.publication_status = 'published' AND w.deleted_at IS NULL \
         FOR SHARE OF c, w",
    )
    .bind(chapter)
    .fetch_optional(conn)
    .await
}

pub async fn add_unlock<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    chapter: Uuid,
    bought: i32,
    given: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO chapter_unlocks (user_id, chapter_id, bought, given) VALUES ($1, $2, $3, $4)",
    )
    .bind(user)
    .bind(chapter)
    .bind(bought)
    .bind(given)
    .execute(db)
    .await
    .map(|_| ())
}

/// Gives the coins of these chapters back, to everyone who used them. Unless
/// `all`, only of the ones still paid. Returns how many people.
pub async fn return_unlocks<'e>(
    db: impl PgExecutor<'e>,
    chapters: &[Uuid],
    all: bool,
    note: &str,
) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "WITH gone AS (DELETE FROM chapter_unlocks u USING chapters c \
           WHERE c.id = u.chapter_id AND c.id = ANY($1) AND u.bought + u.given > 0 \
             AND ($2 OR c.held OR c.free_at > now()) \
           RETURNING u.user_id, u.chapter_id, u.bought, u.given), \
         back AS (INSERT INTO coin_entries (user_id, kind, bought, given, chapter_id, note) \
           SELECT user_id, 'unlock_returned', bought, given, chapter_id, $3 FROM gone RETURNING user_id) \
         SELECT count(DISTINCT user_id) FROM back",
    )
    .bind(chapters)
    .bind(all)
    .bind(note)
    .fetch_one(db)
    .await
}

/// Chapters most opened in the last `days`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OpenedChapter {
    pub chapter_id: Uuid,
    pub work_id: Uuid,
    pub work_title: String,
    pub number: f64,
    pub times: i64,
    pub coins: i64,
}

pub async fn most_opened<'e>(
    db: impl PgExecutor<'e>,
    days: i32,
    limit: i64,
) -> sqlx::Result<Vec<OpenedChapter>> {
    sqlx::query_as(
        "SELECT c.id AS chapter_id, w.id AS work_id, w.title AS work_title, c.number, \
           count(*) AS times, (-sum(e.bought + e.given))::int8 AS coins \
         FROM coin_entries e JOIN chapters c ON c.id = e.chapter_id JOIN works w ON w.id = c.work_id \
         WHERE e.kind = 'unlock' AND e.created_at > now() - make_interval(days => $1) \
         GROUP BY c.id, w.id ORDER BY times DESC, coins DESC, c.id LIMIT $2",
    )
    .bind(days)
    .bind(limit)
    .fetch_all(db)
    .await
}
