//! Notices (new chapters, resolved reports) and per-work mutes. Except for the fan-out and the
//! clean-up, every query is scoped by `user_id`.

use domain::{notification::Notification, Timestamp};
use sqlx::{AssertSqlSafe, PgExecutor};
use uuid::Uuid;

use super::library::{VISIBLE_CHAPTER, VISIBLE_WORK};

/// Notifies everyone who reads or favorited the chapter's work and did not
/// mute it. Does nothing while the work itself is hidden from readers.
pub async fn notify_followers<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
    chapter_id: Uuid,
) -> sqlx::Result<u64> {
    let r = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO notifications (user_id, work_id, chapter_id) \
         SELECT f.user_id, w.id, $2 FROM works w \
         JOIN (SELECT user_id FROM library_entries WHERE work_id = $1 AND status = 'reading' \
               UNION SELECT user_id FROM favorites WHERE work_id = $1) f ON true \
         WHERE w.id = $1 AND {VISIBLE_WORK} \
           AND NOT EXISTS (SELECT 1 FROM notification_mutes m WHERE m.user_id = f.user_id AND m.work_id = $1) \
         ON CONFLICT (chapter_id, user_id) DO NOTHING"
    )))
    .bind(work_id)
    .bind(chapter_id)
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

/// Every notice of the user $1: the ones about new chapters, and the user's
/// resolved reports (a report is its own notice, for 90 days).
const NOTICES: &str = "(SELECT id, user_id, work_id, chapter_id, created_at, read_at, \
      'new_chapter' AS kind FROM notifications WHERE user_id = $1 \
    UNION ALL SELECT id, user_id, work_id, chapter_id, closed_at, notice_read_at, \
      'report_resolved' FROM reports WHERE user_id = $1 AND status = 'resolved' \
        AND closed_at > now() - interval '90 days')";

/// Newest first; keyset on `(created_at, id)`. Notices of chapters that are no
/// longer public are left out.
pub async fn list<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Notification>> {
    sqlx::query_as::<_, Notification>(AssertSqlSafe(format!(
        "SELECT n.id, n.user_id, n.work_id, n.chapter_id, n.created_at, n.read_at, n.kind \
         FROM {NOTICES} n JOIN works w ON w.id = n.work_id JOIN chapters c ON c.id = n.chapter_id \
         WHERE {VISIBLE_WORK} AND {VISIBLE_CHAPTER} \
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
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {NOTICES} n JOIN works w ON w.id = n.work_id \
         JOIN chapters c ON c.id = n.chapter_id \
         WHERE {VISIBLE_WORK} AND {VISIBLE_CHAPTER} {unread}"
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
           WHERE user_id = $1 AND read_at IS NULL AND ($2::uuid[] IS NULL OR id = ANY($2)) RETURNING 1), \
         r AS (UPDATE reports SET notice_read_at = now() \
           WHERE user_id = $1 AND status = 'resolved' AND notice_read_at IS NULL \
             AND ($2::uuid[] IS NULL OR id = ANY($2)) RETURNING 1) \
         SELECT (SELECT count(*) FROM n) + (SELECT count(*) FROM r)",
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
    let r = sqlx::query("DELETE FROM notifications WHERE created_at < $1")
        .bind(before)
        .execute(db)
        .await?;
    Ok(r.rows_affected())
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
