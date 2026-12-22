//! What goes out by push and e-mail: browsers, confirmed addresses and the
//! queue. Creating notices is in `notifications`.

use std::collections::HashMap;

use domain::{
    notification::{DeliveryStatus, NotificationChannel, NotificationKind},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

use super::{
    library::{VISIBLE_CHAPTER, VISIBLE_WORK},
    notifications::{notices, SHOWN},
};
use crate::push::PushTarget;

/// A session that can still be used, of an account in good standing.
pub(super) const LIVE_SESSION: &str = "s.revoked_at IS NULL AND s.refresh_expires_at > now() \
    AND EXISTS (SELECT 1 FROM users x WHERE x.id = s.user_id AND x.status = 'active' AND x.deleted_at IS NULL)";

// ----- browsers -------------------------------------------------------------------

/// One browser per session; a browser that changes account follows the last.
pub async fn save_browser(
    conn: &mut PgConnection,
    session: Uuid,
    t: &PushTarget,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM push_subscriptions WHERE session_id = $1 AND endpoint <> $2")
        .bind(session)
        .bind(&t.endpoint)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO push_subscriptions (session_id, endpoint, p256dh, auth) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (endpoint) DO UPDATE SET session_id = $1, p256dh = $3, auth = $4, created_at = now()",
    )
    .bind(session)
    .bind(&t.endpoint)
    .bind(&t.p256dh)
    .bind(&t.auth)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn remove_browser<'e>(db: impl PgExecutor<'e>, session: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM push_subscriptions WHERE session_id = $1")
        .bind(session)
        .execute(db)
        .await
        .map(|_| ())
}

pub async fn forget_browser<'e>(db: impl PgExecutor<'e>, endpoint: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM push_subscriptions WHERE endpoint = $1")
        .bind(endpoint)
        .execute(db)
        .await
        .map(|_| ())
}

pub async fn has_browser<'e>(db: impl PgExecutor<'e>, session: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM push_subscriptions WHERE session_id = $1)")
        .bind(session)
        .fetch_one(db)
        .await
}

/// The latest browsers where the user is signed in.
pub async fn browsers<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Vec<PushTarget>> {
    let rows: Vec<(String, Vec<u8>, Vec<u8>)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT p.endpoint, p.p256dh, p.auth FROM push_subscriptions p JOIN sessions s ON s.id = p.session_id \
         WHERE s.user_id = $1 AND {LIVE_SESSION} ORDER BY p.created_at DESC LIMIT 10"
    )))
    .bind(user)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(endpoint, p256dh, auth)| PushTarget {
            endpoint,
            p256dh,
            auth,
        })
        .collect())
}

// ----- addresses ------------------------------------------------------------------

/// Whether the current address of the user is confirmed.
pub async fn email_confirmed<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM email_settings e JOIN users u ON u.id = e.user_id \
           WHERE e.user_id = $1 AND e.confirmed_email = u.email)",
    )
    .bind(user)
    .fetch_one(db)
    .await
}

/// A new link takes the place of the last one.
pub async fn ask_confirmation<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    email: &str,
    hash: &[u8],
    expires_at: Timestamp,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO email_settings (user_id, pending_email, pending_hash, pending_expires_at) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (user_id) DO UPDATE SET pending_email = $2, pending_hash = $3, pending_expires_at = $4",
    )
    .bind(user)
    .bind(email)
    .bind(hash)
    .bind(expires_at)
    .execute(db)
    .await
    .map(|_| ())
}

/// `false`: unknown or expired link, or the address changed. The first digest
/// starts from here.
pub async fn confirm_email<'e>(db: impl PgExecutor<'e>, hash: &[u8]) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE email_settings e SET confirmed_email = e.pending_email, last_digest_at = now(), \
           pending_email = NULL, pending_hash = NULL, pending_expires_at = NULL \
         FROM users u WHERE e.pending_hash = $1 AND e.pending_expires_at > now() \
           AND u.id = e.user_id AND u.email = e.pending_email AND u.deleted_at IS NULL",
    )
    .bind(hash)
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn user_of_unsubscribe<'e>(
    db: impl PgExecutor<'e>,
    token: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT user_id FROM deliveries WHERE unsubscribe_token = $1")
        .bind(token)
        .fetch_optional(db)
        .await
}

/// No more e-mails about notices, not even what waits.
pub async fn stop_emails(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE notification_preferences SET enabled = false WHERE user_id = $1 AND channel = 'email'",
    )
    .bind(user)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "DELETE FROM deliveries WHERE user_id = $1 AND channel = 'email' AND status = 'pending'",
    )
    .bind(user)
    .execute(conn)
    .await
    .map(|_| ())
}

// ----- the queue ------------------------------------------------------------------

/// Starts the digest of `until` for who wants it. Each person enters once,
/// whatever the number of instances. After a stop, up to a week is recovered.
pub async fn enqueue_digests<'e>(db: impl PgExecutor<'e>, until: Timestamp) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "WITH due AS (SELECT e.user_id, e.last_digest_at FROM email_settings e JOIN users u ON u.id = e.user_id \
             WHERE e.confirmed_email = u.email AND u.status = 'active' AND u.deleted_at IS NULL \
               AND e.last_digest_at < $1 FOR UPDATE OF e SKIP LOCKED), \
           done AS (UPDATE email_settings e SET last_digest_at = $1 FROM due WHERE e.user_id = due.user_id) \
         INSERT INTO deliveries (user_id, channel, since, until, unsubscribe_token) \
         SELECT due.user_id, 'email', GREATEST(due.last_digest_at, $1 - interval '7 days'), $1, \
           replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', '') \
         FROM due WHERE EXISTS (SELECT 1 FROM notification_preferences p \
           WHERE p.user_id = due.user_id AND p.channel = 'email' AND p.enabled)",
    )
    .bind(until)
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Delivery {
    pub id: Uuid,
    pub user_id: Uuid,
    pub channel: NotificationChannel,
    pub notice_id: Option<Uuid>,
    pub since: Option<Timestamp>,
    pub until: Option<Timestamp>,
    pub attempts: i32,
    pub unsubscribe_token: Option<String>,
}

/// Takes what is due. The next attempt is set before this one (5, 15, 45
/// minutes…), so another instance doesn't repeat it and nothing is lost if
/// this one stops midway.
pub async fn take<'e>(db: impl PgExecutor<'e>, limit: i64) -> sqlx::Result<Vec<Delivery>> {
    sqlx::query_as(
        "UPDATE deliveries d SET attempts = d.attempts + 1, \
           next_at = now() + interval '5 minutes' * power(3, d.attempts) \
         WHERE d.id IN (SELECT id FROM deliveries WHERE status = 'pending' AND next_at <= now() \
           ORDER BY next_at LIMIT $1 FOR UPDATE SKIP LOCKED) \
         RETURNING d.id, d.user_id, d.channel, d.notice_id, d.since, d.until, d.attempts, d.unsubscribe_token",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn sent<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE deliveries SET status = 'sent', done_at = now(), error = NULL WHERE id = $1",
    )
    .bind(id)
    .execute(db)
    .await
    .map(|_| ())
}

/// `last`: no more attempts.
pub async fn went_wrong<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    error: &str,
    last: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE deliveries SET error = $2, status = CASE WHEN $3 THEN 'failed' ELSE status END, \
           done_at = CASE WHEN $3 THEN now() END WHERE id = $1",
    )
    .bind(id)
    .bind(error)
    .bind(last)
    .execute(db)
    .await
    .map(|_| ())
}

/// There was nothing to say any more.
pub async fn drop_delivery<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM deliveries WHERE id = $1")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

/// A notice with the names it needs.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct NoticeLine {
    pub kind: NotificationKind,
    pub chapter_id: Option<Uuid>,
    pub list_id: Option<Uuid>,
    /// The answered comment.
    pub thread_id: Option<Uuid>,
    pub work_title: Option<String>,
    pub chapter_number: Option<f64>,
    pub list_title: Option<String>,
    pub actor: Option<String>,
}

/// The unread notices of a delivery the user still wants on that channel and
/// can open, in order.
pub async fn lines<'e>(
    db: impl PgExecutor<'e>,
    d: &Delivery,
    limit: i64,
) -> sqlx::Result<Vec<NoticeLine>> {
    let notices = notices();
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT n.kind, n.chapter_id, n.list_id, n.thread_id, w.title AS work_title, \
           c.number::float8 AS chapter_number, rl.title AS list_title, a.display_name AS actor \
         FROM {notices} n {SHOWN} LEFT JOIN reading_lists rl ON rl.id = n.list_id \
           LEFT JOIN users a ON a.id = n.actor_id AND a.deleted_at IS NULL \
         WHERE (n.work_id IS NULL OR ({VISIBLE_WORK} AND {VISIBLE_CHAPTER})) AND n.read_at IS NULL \
           AND ($2::uuid IS NULL OR n.id = $2) \
           AND ($3::timestamptz IS NULL OR (n.created_at > $3 AND n.created_at <= $4)) \
           AND EXISTS (SELECT 1 FROM notification_preferences p WHERE p.user_id = $1 AND p.topic = n.kind \
             AND p.channel = $5 AND p.enabled) \
         ORDER BY n.created_at, n.id LIMIT $6"
    )))
    .bind(d.user_id)
    .bind(d.notice_id)
    .bind(d.since)
    .bind(d.until)
    .bind(d.channel)
    .bind(limit)
    .fetch_all(db)
    .await
}

// ----- the panel ------------------------------------------------------------------

/// How many of each kind in the last 7 days.
pub async fn totals<'e>(
    db: impl PgExecutor<'e>,
) -> sqlx::Result<HashMap<(NotificationChannel, DeliveryStatus), i64>> {
    let rows: Vec<(NotificationChannel, DeliveryStatus, i64)> = sqlx::query_as(
        "SELECT channel, status, count(*) FROM deliveries WHERE created_at > now() - interval '7 days' GROUP BY 1, 2",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(c, s, n)| ((c, s), n)).collect())
}

/// `(browsers with push on, people who get the digest)`.
pub async fn audience<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<(i64, i64)> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT (SELECT count(*) FROM push_subscriptions p JOIN sessions s ON s.id = p.session_id WHERE {LIVE_SESSION}), \
           (SELECT count(*) FROM email_settings e JOIN users u ON u.id = e.user_id AND u.status = 'active' AND u.deleted_at IS NULL \
             WHERE e.confirmed_email = u.email AND EXISTS (SELECT 1 FROM notification_preferences n \
               WHERE n.user_id = u.id AND n.channel = 'email' AND n.enabled))"
    )))
    .fetch_one(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Problem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub username: String,
    pub channel: NotificationChannel,
    pub status: DeliveryStatus,
    pub attempts: i32,
    pub error: String,
    pub created_at: Timestamp,
    pub next_at: Timestamp,
}

/// What failed or waits for another attempt, the latest first.
pub async fn problems<'e>(
    db: impl PgExecutor<'e>,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Problem>> {
    sqlx::query_as(
        "SELECT d.id, d.user_id, u.username, d.channel, d.status, d.attempts, d.error, d.created_at, d.next_at \
         FROM deliveries d JOIN users u ON u.id = d.user_id WHERE d.error IS NOT NULL \
           AND ($1::timestamptz IS NULL OR (d.created_at, d.id) < ($1, $2)) \
         ORDER BY d.created_at DESC, d.id DESC LIMIT $3",
    )
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn problem_total<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM deliveries WHERE error IS NOT NULL")
        .fetch_one(db)
        .await
}

/// Back to the queue, now. `false` when it did not fail.
pub async fn retry<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE deliveries SET status = 'pending', attempts = 0, next_at = now(), done_at = NULL \
         WHERE id = $1 AND status = 'failed'",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// Old records, and browsers whose session ended.
pub async fn clean<'e>(db: impl PgExecutor<'e>, before: Timestamp) -> sqlx::Result<()> {
    sqlx::query(
        "WITH p AS (DELETE FROM push_subscriptions p USING sessions s WHERE s.id = p.session_id \
           AND (s.revoked_at IS NOT NULL OR s.refresh_expires_at < now())) \
         DELETE FROM deliveries WHERE created_at < $1",
    )
    .bind(before)
    .execute(db)
    .await
    .map(|_| ())
}
