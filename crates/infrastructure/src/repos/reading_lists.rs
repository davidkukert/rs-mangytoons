use std::collections::HashMap;

use domain::{catalog::Work, reading_list::ReadingList};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

use super::{showcase::PUBLIC_WORK, works::WORK_COLUMNS};

const COLUMNS: &str = "l.id, l.user_id, l.title, l.description, l.created_at, l.updated_at";

/// The most recently changed first.
pub async fn of_user<'e>(db: impl PgExecutor<'e>, user: Uuid) -> sqlx::Result<Vec<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM reading_lists l WHERE l.user_id = $1 ORDER BY l.updated_at DESC, l.id"
    )))
    .bind(user)
    .fetch_all(db)
    .await
}

pub async fn find<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM reading_lists l WHERE l.id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Changes to one list wait for each other.
pub async fn lock<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<ReadingList>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM reading_lists l WHERE l.id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// How many lists the user has; new ones wait until the transaction ends.
pub async fn lock_and_count(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<i64> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('reading-lists:' || $1::text, 0))")
        .bind(user)
        .execute(&mut *conn)
        .await?;
    sqlx::query_scalar("SELECT count(*) FROM reading_lists WHERE user_id = $1")
        .bind(user)
        .fetch_one(conn)
        .await
}

pub async fn insert<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    title: &str,
    description: &str,
) -> sqlx::Result<ReadingList> {
    sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO reading_lists AS l (id, user_id, title, description) VALUES ($1, $2, $3, $4) \
         RETURNING {COLUMNS}"
    )))
    .bind(domain::new_id())
    .bind(user)
    .bind(title)
    .bind(description)
    .fetch_one(db)
    .await
}

pub async fn update<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    title: &str,
    description: &str,
) -> sqlx::Result<ReadingList> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE reading_lists l SET title = $2, description = $3, updated_at = now() \
         WHERE l.id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(title)
    .bind(description)
    .fetch_one(db)
    .await
}

pub async fn touch<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<ReadingList> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE reading_lists l SET updated_at = now() WHERE l.id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .fetch_one(db)
    .await
}

pub async fn delete<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM reading_lists WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Every work of the list, also the ones readers can't open now.
pub async fn size<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM reading_list_works WHERE list_id = $1")
        .bind(id)
        .fetch_one(db)
        .await
}

/// Puts the work at the end. `false` when it was there already.
pub async fn add<'e>(db: impl PgExecutor<'e>, id: Uuid, work: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "INSERT INTO reading_list_works (list_id, work_id, position) \
         SELECT $1, $2, COALESCE(max(position), 0) + 1 FROM reading_list_works WHERE list_id = $1 \
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(work)
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn remove<'e>(db: impl PgExecutor<'e>, id: Uuid, work: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM reading_list_works WHERE list_id = $1 AND work_id = $2")
        .bind(id)
        .bind(work)
        .execute(db)
        .await?;
    Ok(r.rows_affected() == 1)
}

/// The given works first, in this order; any other keeps its place after them.
pub async fn reorder<'e>(db: impl PgExecutor<'e>, id: Uuid, works: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE reading_list_works lw SET position = x.n FROM ( \
           SELECT i.work_id, row_number() OVER (ORDER BY o.n NULLS LAST, i.position, i.work_id)::int AS n \
           FROM reading_list_works i LEFT JOIN unnest($2::uuid[]) WITH ORDINALITY AS o(work_id, n) \
             ON o.work_id = i.work_id WHERE i.list_id = $1 \
         ) x WHERE lw.list_id = $1 AND lw.work_id = x.work_id",
    )
    .bind(id)
    .bind(works)
    .execute(db)
    .await?;
    Ok(())
}

/// Works readers can open, in the order of the list; keyset on `(position, id)`.
pub async fn works<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    after: Option<(i32, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<(i32, Work)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        position: i32,
        #[sqlx(flatten)]
        work: Work,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT lw.position, {WORK_COLUMNS} FROM reading_list_works lw JOIN works w ON w.id = lw.work_id \
         WHERE lw.list_id = $1 AND {PUBLIC_WORK} \
           AND ($2::int IS NULL OR (lw.position, lw.work_id) > ($2, $3)) \
         ORDER BY lw.position, lw.work_id LIMIT $4"
    )))
    .bind(id)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.position, r.work)).collect())
}

/// Readable works of each list: the first `limit` and how many there are.
pub async fn previews<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
    limit: i64,
) -> sqlx::Result<HashMap<Uuid, (i64, Vec<Work>)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        list_id: Uuid,
        total: i64,
        #[sqlx(flatten)]
        work: Work,
    }
    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT x.list_id, x.total, {WORK_COLUMNS} FROM ( \
           SELECT lw.list_id, lw.work_id, count(*) OVER (PARTITION BY lw.list_id) AS total, \
             row_number() OVER (PARTITION BY lw.list_id ORDER BY lw.position, lw.work_id) AS n \
           FROM reading_list_works lw JOIN works w ON w.id = lw.work_id \
           WHERE lw.list_id = ANY($1) AND {PUBLIC_WORK} \
         ) x JOIN works w ON w.id = x.work_id WHERE x.n <= $2 ORDER BY x.list_id, x.n"
    )))
    .bind(ids)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, (i64, Vec<Work>)> = HashMap::new();
    for r in rows {
        let e = out.entry(r.list_id).or_insert((r.total, Vec::new()));
        e.1.push(r.work);
    }
    Ok(out)
}

/// Which of the user's lists have the work.
pub async fn with_work<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    work: Uuid,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT l.id FROM reading_lists l JOIN reading_list_works lw ON lw.list_id = l.id \
         WHERE l.user_id = $1 AND lw.work_id = $2",
    )
    .bind(user)
    .bind(work)
    .fetch_all(db)
    .await
}
