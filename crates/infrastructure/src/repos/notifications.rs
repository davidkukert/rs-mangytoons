//! Notices (new chapters, resolved reports, decisions about lists) and per-work mutes. Except for the fan-out and the
//! clean-up, every query is scoped by `user_id`.

use domain::{
    notification::{Notification, NotificationChannel, NotificationKind, NotificationTopic},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgExecutor};
use uuid::Uuid;

use super::{
    deliveries::LIVE_SESSION,
    library::{VISIBLE_CHAPTER, VISIBLE_WORK},
    reading_lists::LISTED,
};

/// Whether the user (an SQL expression) wants the topic on the channel.
fn wants(user: &str, topic: NotificationTopic, channel: NotificationChannel) -> String {
    format!(
        "COALESCE((SELECT s.enabled FROM notification_preferences s WHERE s.user_id = {user} \
           AND s.topic = '{topic}' AND s.channel = '{channel}'), {})",
        channel.default_enabled()
    )
}

/// `(in the bell, anywhere)`: a notice that is not wanted anywhere is not made.
pub(super) fn wanted(user: &str, topic: NotificationTopic) -> (String, String) {
    let bell = wants(user, topic, NotificationChannel::Bell);
    let push = wants(user, topic, NotificationChannel::Push);
    let email = wants(user, topic, NotificationChannel::Email);
    let any = format!("({bell} OR {push} OR {email})");
    (bell, any)
}

/// Queues the push messages of the notices `n (id, user_id)` just made.
pub(super) fn enqueue_push(topic: NotificationTopic) -> String {
    format!(
        "INSERT INTO deliveries (user_id, channel, notice_id) SELECT n.user_id, 'push', n.id FROM n \
         WHERE {} AND EXISTS (SELECT 1 FROM push_subscriptions p JOIN sessions s ON s.id = p.session_id \
           WHERE s.user_id = n.user_id AND {LIVE_SESSION})",
        wants("n.user_id", topic, NotificationChannel::Push)
    )
}

/// Notifies, once each, everyone who reads or favorited the chapter's work or
/// follows a group that translated it, and did not mute the work. Does nothing while the work itself is hidden from readers.
pub async fn notify_followers<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
    chapter_id: Uuid,
) -> sqlx::Result<()> {
    let (bell, any) = wanted("f.user_id", NotificationTopic::NewChapter);
    let push = enqueue_push(NotificationTopic::NewChapter);
    sqlx::query(AssertSqlSafe(format!(
        "WITH n AS (INSERT INTO notifications (user_id, work_id, chapter_id, in_bell) \
         SELECT f.user_id, w.id, $2, {bell} FROM works w \
         JOIN (SELECT user_id FROM library_entries WHERE work_id = $1 AND status = 'reading' \
               UNION SELECT user_id FROM favorites WHERE work_id = $1 \
               UNION SELECT gf.user_id FROM group_follows gf \
                 JOIN chapter_groups cg ON cg.group_id = gf.group_id AND cg.chapter_id = $2 \
                 JOIN scan_groups g ON g.id = gf.group_id AND g.status <> 'suspended') f ON true \
         WHERE w.id = $1 AND {VISIBLE_WORK} \
           AND NOT EXISTS (SELECT 1 FROM notification_mutes m WHERE m.user_id = f.user_id AND m.work_id = $1) AND {any} \
         ON CONFLICT (chapter_id, user_id) DO NOTHING RETURNING id, user_id) {push}"
    )))
    .bind(work_id)
    .bind(chapter_id)
    .execute(db)
    .await
    .map(|_| ())
}

/// Every notice of the user $1: the ones about new chapters, the user's
/// resolved reports (a report is its own notice, for 90 days) and the others.
pub(super) fn notices() -> String {
    format!(
    "(SELECT id, user_id, work_id, chapter_id, NULL::uuid AS list_id, NULL::uuid AS thread_id, NULL::uuid AS actor_id, created_at, read_at, in_bell, \
      'new_chapter' AS kind, NULL::uuid AS group_id, '' AS subject, '' AS note FROM notifications WHERE user_id = $1 \
    UNION ALL SELECT id, user_id, work_id, chapter_id, NULL, NULL, NULL, closed_at, notice_read_at, true, \
      'report_resolved', NULL, '', '' FROM reports WHERE user_id = $1 AND status = 'resolved' \
        AND closed_at > now() - interval '90 days' \
    UNION ALL SELECT id, user_id, NULL, NULL, NULL, NULL, NULL, created_at, read_at, true, \
      kind, group_id, subject, note FROM group_notices WHERE user_id = $1 \
    UNION ALL SELECT o.id, o.user_id, m.work_id, m.chapter_id, COALESCE(o.list_id, m.list_id), m.parent_id, \
      COALESCE(m.user_id, CASE WHEN o.kind = 'new_list' THEN l.user_id END), \
      o.created_at, o.read_at, o.in_bell, o.kind, NULL, '', '' \
      FROM user_notices o LEFT JOIN comments m ON m.id = o.comment_id \
        LEFT JOIN reading_lists l ON l.id = COALESCE(o.list_id, m.list_id) \
      WHERE o.user_id = $1 AND (o.comment_id IS NULL OR (m.hidden_at IS NULL AND m.deleted_at IS NULL \
        AND (SELECT enabled FROM comment_settings) \
        AND (EXISTS (SELECT 1 FROM works k WHERE k.id = m.work_id AND k.comments_enabled) \
          OR (l.comments_enabled AND {LISTED})))) \
        AND (o.kind <> 'new_list' OR {LISTED}) \
        AND NOT EXISTS (SELECT 1 FROM user_blocks b WHERE b.user_id = $1 \
          AND (b.blocked_id = m.user_id OR (o.kind = 'new_list' AND b.blocked_id = l.user_id))))"
    )
}
/// Notices about a chapter readers can no longer open are left out.
pub(super) const SHOWN: &str =
    "LEFT JOIN works w ON w.id = n.work_id LEFT JOIN chapters c ON c.id = n.chapter_id";

/// Newest first; keyset on `(created_at, id)`.
pub async fn list<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Notification>> {
    let notices = notices();
    sqlx::query_as::<_, Notification>(AssertSqlSafe(format!(
        "SELECT n.id, n.user_id, n.work_id, n.chapter_id, n.list_id, n.thread_id, n.actor_id, n.created_at, n.read_at, n.kind, \
           n.group_id, n.subject, n.note \
         FROM {notices} n {SHOWN} \
         WHERE n.in_bell AND (n.work_id IS NULL OR ({VISIBLE_WORK} AND {VISIBLE_CHAPTER})) \
           AND ($2::timestamptz IS NULL OR (n.created_at, n.id) < ($2, $3)) \
         ORDER BY n.created_at DESC, n.id DESC LIMIT $4"
    )))
    .bind(user_id)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    unread_only: bool,
) -> sqlx::Result<i64> {
    let unread = if unread_only {
        "AND n.read_at IS NULL"
    } else {
        ""
    };
    let notices = notices();
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {notices} n {SHOWN} \
         WHERE n.in_bell AND (n.work_id IS NULL OR ({VISIBLE_WORK} AND {VISIBLE_CHAPTER})) {unread}"
    )))
    .bind(user_id)
    .fetch_one(db)
    .await
}

/// Marks the given notices of the user (all of them with `None`) as read.
pub async fn mark_read<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    ids: Option<&[Uuid]>,
) -> sqlx::Result<u64> {
    let r = sqlx::query_scalar::<_, i64>(
        "WITH n AS (UPDATE notifications SET read_at = now() \
           WHERE user_id = $1 AND read_at IS NULL AND ($2::uuid[] IS NULL OR id = ANY($2)) RETURNING in_bell), \
         r AS (UPDATE reports SET notice_read_at = now() \
           WHERE user_id = $1 AND status = 'resolved' AND notice_read_at IS NULL \
             AND ($2::uuid[] IS NULL OR id = ANY($2)) RETURNING 1), \
         o AS (UPDATE user_notices SET read_at = now() \
           WHERE user_id = $1 AND read_at IS NULL AND ($2::uuid[] IS NULL OR id = ANY($2)) RETURNING in_bell), \
         g AS (UPDATE group_notices SET read_at = now() \
           WHERE user_id = $1 AND read_at IS NULL AND ($2::uuid[] IS NULL OR id = ANY($2)) RETURNING 1) \
         SELECT (SELECT count(*) FROM g) + (SELECT count(*) FROM n WHERE in_bell) + (SELECT count(*) FROM r) + (SELECT count(*) FROM o WHERE in_bell)",
    )
    .bind(user_id)
    .bind(ids)
    .fetch_one(db)
    .await?;
    Ok(r as u64)
}

pub async fn mark_chapter_read<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    chapter_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE notifications SET read_at = now() \
         WHERE chapter_id = $2 AND user_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .bind(chapter_id)
    .execute(db)
    .await
    .map(|_| ())
}

pub async fn delete_older_than<'e>(
    db: impl PgExecutor<'e>,
    before: Timestamp,
) -> sqlx::Result<u64> {
    let n: i64 = sqlx::query_scalar(
        "WITH n AS (DELETE FROM notifications WHERE created_at < $1 RETURNING 1), \
         o AS (DELETE FROM user_notices WHERE created_at < $1 RETURNING 1), \
         g AS (DELETE FROM group_notices WHERE created_at < $1) \
         SELECT (SELECT count(*) FROM n) + (SELECT count(*) FROM o)",
    )
    .bind(before)
    .fetch_one(db)
    .await?;
    Ok(n as u64)
}

pub async fn set_muted<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_id: Uuid,
    muted: bool,
) -> sqlx::Result<()> {
    let sql = if muted {
        "INSERT INTO notification_mutes (user_id, work_id) VALUES ($1, $2) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM notification_mutes WHERE user_id = $1 AND work_id = $2"
    };
    sqlx::query(sql)
        .bind(user_id)
        .bind(work_id)
        .execute(db)
        .await
        .map(|_| ())
}

/// Which of the works the user muted.
pub async fn muted_among<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    work_ids: &[Uuid],
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT work_id FROM notification_mutes WHERE user_id = $1 AND work_id = ANY($2)",
    )
    .bind(user_id)
    .bind(work_ids)
    .fetch_all(db)
    .await
}

pub async fn notify_about_list<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    kind: NotificationKind,
    list_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO user_notices (user_id, kind, list_id) VALUES ($1, $2, $3)")
        .bind(user_id)
        .bind(kind)
        .bind(list_id)
        .execute(db)
        .await
        .map(|_| ())
}

pub async fn notify_about_profile<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    kind: NotificationKind,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO user_notices (user_id, kind) VALUES ($1, $2)")
        .bind(user_id)
        .bind(kind)
        .execute(db)
        .await
        .map(|_| ())
}

/// Tells the author of the answered comment, unless they answered themselves
/// or turned these notices off.
pub async fn notify_about_reply<'e>(db: impl PgExecutor<'e>, reply_id: Uuid) -> sqlx::Result<()> {
    let (bell, any) = wanted("p.user_id", NotificationTopic::CommentReply);
    let push = enqueue_push(NotificationTopic::CommentReply);
    sqlx::query(AssertSqlSafe(format!(
        "WITH n AS (INSERT INTO user_notices (user_id, kind, comment_id, in_bell) \
         SELECT p.user_id, $2, c.id, {bell} FROM comments c JOIN comments p ON p.id = c.parent_id \
         WHERE c.id = $1 AND p.user_id IS NOT NULL AND p.user_id IS DISTINCT FROM c.user_id \
           AND NOT EXISTS (SELECT 1 FROM user_blocks b WHERE b.user_id = p.user_id AND b.blocked_id = c.user_id) \
           AND {any} RETURNING id, user_id) {push}"
    )))
    .bind(reply_id)
    .bind(NotificationKind::CommentReply)
    .execute(db)
    .await
    .map(|_| ())
}

/// The choices the user made.
pub async fn preferences<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
) -> sqlx::Result<Vec<(NotificationTopic, NotificationChannel, bool)>> {
    sqlx::query_as(
        "SELECT topic, channel, enabled FROM notification_preferences WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn set_preference<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    topic: NotificationTopic,
    channel: NotificationChannel,
    enabled: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO notification_preferences (user_id, topic, channel, enabled) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (user_id, topic, channel) DO UPDATE SET enabled = $4",
    )
    .bind(user_id)
    .bind(topic)
    .bind(channel)
    .bind(enabled)
    .execute(db)
    .await
    .map(|_| ())
}
