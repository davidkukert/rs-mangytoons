//! What was asked in a coin, and what arrived at the wallet of the shop.

use chrono::Duration;
use domain::{
    crypto::{CryptoCoin, CryptoQuote, TransferProblem, LATE_MINUTES},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

use crate::chain::Incoming;

const QUOTE: &str =
    "q.id, q.order_id, q.coin, q.reference, q.amount, q.rate, q.wallet, q.created_at, q.expires_at";

/// The price of an order in a coin, still good for some minutes.
pub async fn good_quote<'e>(
    db: impl PgExecutor<'e>,
    order: Uuid,
    coin: CryptoCoin,
    wallet: &str,
) -> sqlx::Result<Option<CryptoQuote>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {QUOTE} FROM crypto_quotes q WHERE q.order_id = $1 AND q.coin = $2 AND q.wallet = $3 \
           AND q.expires_at > now() + interval '10 minutes' ORDER BY q.created_at DESC LIMIT 1"
    )))
    .bind(order)
    .bind(coin)
    .bind(wallet)
    .fetch_optional(db)
    .await
}

/// `None`: another quote of these days asks for the same amount.
pub async fn add_quote(
    conn: &mut PgConnection,
    q: &CryptoQuote,
) -> sqlx::Result<Option<CryptoQuote>> {
    // one at a time, or two could take the same amount
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('crypto_quotes'))")
        .execute(&mut *conn)
        .await?;
    sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO crypto_quotes AS q (id, order_id, coin, reference, amount, rate, wallet, expires_at) \
         SELECT $1, $2, $3, $4, $5, $6, $7, $8 WHERE NOT EXISTS (SELECT 1 FROM crypto_quotes o \
           WHERE o.coin = $3 AND o.amount = $5 AND o.expires_at > now() - interval '2 days') RETURNING {QUOTE}"
    )))
    .bind(q.id)
    .bind(q.order_id)
    .bind(q.coin)
    .bind(&q.reference)
    .bind(q.amount)
    .bind(q.rate)
    .bind(&q.wallet)
    .bind(q.expires_at)
    .fetch_optional(conn)
    .await
}

/// What a payment is for: the code in it or, typed by hand, the exact amount
/// someone was asked for at that time.
pub async fn quote_of<'e>(
    db: impl PgExecutor<'e>,
    coin: CryptoCoin,
    t: &Incoming,
) -> sqlx::Result<Option<CryptoQuote>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {QUOTE} FROM crypto_quotes q WHERE q.reference = ANY($1) \
           OR (q.coin = $2 AND q.amount = $3 AND $4 BETWEEN q.created_at - $5 AND q.expires_at + $5) \
         ORDER BY q.reference = ANY($1) DESC, q.created_at DESC, q.id LIMIT 1"
    )))
    .bind(&t.keys)
    .bind(coin)
    .bind(t.amount)
    .bind(t.at)
    .bind(Duration::minutes(LATE_MINUTES))
    .fetch_optional(db)
    .await
}

/// The signatures that were not kept yet.
pub async fn unknown<'e>(
    db: impl PgExecutor<'e>,
    coin: CryptoCoin,
    signatures: &[String],
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT s FROM unnest($2::text[]) s \
         WHERE NOT EXISTS (SELECT 1 FROM crypto_transfers t WHERE t.signature = s AND t.coin = $1)",
    )
    .bind(coin)
    .bind(signatures)
    .fetch_all(db)
    .await
}

/// `false`: it was already here.
pub async fn add_transfer<'e>(
    db: impl PgExecutor<'e>,
    coin: CryptoCoin,
    t: &Incoming,
    quote: Option<Uuid>,
    problem: Option<TransferProblem>,
) -> sqlx::Result<bool> {
    sqlx::query(
        "INSERT INTO crypto_transfers (coin, signature, amount, sender, sent_at, quote_id, status, problem) \
         VALUES ($1, $2, $3, $4, $5, $6, CASE WHEN $7::text IS NULL THEN 'counted' ELSE 'review' END, $7) \
         ON CONFLICT DO NOTHING",
    )
    .bind(coin)
    .bind(&t.signature)
    .bind(t.amount)
    .bind(&t.sender)
    .bind(t.at)
    .bind(quote)
    .bind(problem)
    .execute(db)
    .await
    .map(|r| r.rows_affected() == 1)
}

/// What arrived in time for a quote that isn't paid yet.
pub async fn received<'e>(db: impl PgExecutor<'e>, quote: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT COALESCE(sum(amount), 0)::bigint FROM crypto_transfers \
         WHERE quote_id = $1 AND status = 'review' AND problem = 'short'",
    )
    .bind(quote)
    .fetch_one(db)
    .await
}

/// The parts that together paid a quote.
pub async fn count_parts<'e>(db: impl PgExecutor<'e>, quote: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE crypto_transfers SET status = 'counted', problem = NULL \
         WHERE quote_id = $1 AND status = 'review' AND problem = 'short'",
    )
    .bind(quote)
    .execute(db)
    .await
    .map(|_| ())
}

/// How far an account was read, since when.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Scan {
    pub cursor: Option<String>,
    pub started_at: Timestamp,
}

pub async fn scan<'e>(
    db: impl PgExecutor<'e>,
    coin: CryptoCoin,
    account: &str,
) -> sqlx::Result<Option<Scan>> {
    sqlx::query_as("SELECT cursor, started_at FROM crypto_scans WHERE coin = $1 AND account = $2")
        .bind(coin)
        .bind(account)
        .fetch_optional(db)
        .await
}

/// Starts to read an account from now on; one of another wallet starts over.
pub async fn start_scan<'e>(
    db: impl PgExecutor<'e>,
    coin: CryptoCoin,
    account: &str,
    cursor: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO crypto_scans AS s (coin, account, cursor) VALUES ($1, $2, $3) \
         ON CONFLICT (coin) DO UPDATE SET account = $2, cursor = $3, started_at = now() WHERE s.account <> $2",
    )
    .bind(coin)
    .bind(account)
    .bind(cursor)
    .execute(db)
    .await
    .map(|_| ())
}

pub async fn move_scan<'e>(
    db: impl PgExecutor<'e>,
    coin: CryptoCoin,
    account: &str,
    cursor: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE crypto_scans SET cursor = $3 WHERE coin = $1 AND account = $2")
        .bind(coin)
        .bind(account)
        .bind(cursor)
        .execute(db)
        .await
        .map(|_| ())
}
