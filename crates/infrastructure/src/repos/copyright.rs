use domain::{
    copyright::{Claim, ClaimRole, ClaimStatus},
    Timestamp,
};
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use uuid::Uuid;

const COLUMNS: &str =
    "k.id, k.number, k.claimant, k.email, k.role, k.holder, k.work_id, k.work_title, \
    k.chapter_ids, k.chapters, k.proof, k.status, k.created_at, k.due_at, k.decided_at, k.answer, \
    k.answered_at, k.work_was_public, k.were_public, k.contest, k.contested_at, k.settled_at";
/// Someone of the team has to decide something.
const WAITING: &str = "(k.status = 'open' OR (k.status = 'upheld' AND k.contested_at IS NOT NULL AND k.settled_at IS NULL))";

/// Id and title of a work readers can see.
pub async fn public_work<'e>(
    db: impl PgExecutor<'e>,
    slug: &str,
) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT w.id, w.title FROM works w WHERE w.slug = $1 AND {}",
        super::library::VISIBLE_WORK
    )))
    .bind(slug)
    .fetch_optional(db)
    .await
}

/// Public chapters whose number is in `from..=to`.
pub async fn chapters_between<'e>(
    db: impl PgExecutor<'e>,
    work: Uuid,
    (from, to): (f64, f64),
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT c.id FROM chapters c WHERE c.work_id = $1 AND c.number BETWEEN $2 AND $3 AND {}",
        super::library::VISIBLE_CHAPTER
    )))
    .bind(work)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

pub struct NewClaim<'a> {
    pub id: Uuid,
    pub claimant: &'a str,
    pub email: &'a str,
    pub role: ClaimRole,
    pub holder: &'a str,
    pub work_id: Uuid,
    pub work_title: &'a str,
    pub chapter_ids: &'a [Uuid],
    pub chapters: &'a str,
    pub proof: &'a str,
    pub token_hash: &'a [u8],
}

pub async fn insert<'e>(db: impl PgExecutor<'e>, c: &NewClaim<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO copyright_claims (id, claimant, email, role, holder, work_id, work_title, \
           chapter_ids, chapters, proof, token_hash) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(c.id)
    .bind(c.claimant)
    .bind(c.email)
    .bind(c.role)
    .bind(c.holder)
    .bind(c.work_id)
    .bind(c.work_title)
    .bind(c.chapter_ids)
    .bind(c.chapters)
    .bind(c.proof)
    .bind(c.token_hash)
    .execute(db)
    .await
    .map(|_| ())
}

/// Erases requests whose e-mail was never confirmed.
pub async fn forget_unconfirmed<'e>(
    db: impl PgExecutor<'e>,
    before: Timestamp,
) -> sqlx::Result<u64> {
    sqlx::query("DELETE FROM copyright_claims WHERE status = 'unconfirmed' AND created_at < $1")
        .bind(before)
        .execute(db)
        .await
        .map(|r| r.rows_affected())
}

pub async fn delete<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM copyright_claims WHERE id = $1 AND status = 'unconfirmed'")
        .bind(id)
        .execute(db)
        .await
        .map(|_| ())
}

/// The link of the e-mail works once.
pub async fn confirm<'e>(
    db: impl PgExecutor<'e>,
    token_hash: &[u8],
    created_after: Timestamp,
    due_at: Timestamp,
) -> sqlx::Result<Option<Claim>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE copyright_claims k SET status = 'open', token_hash = NULL, due_at = $3 \
         WHERE k.token_hash = $1 AND k.status = 'unconfirmed' AND k.created_at > $2 \
         RETURNING {COLUMNS}"
    )))
    .bind(token_hash)
    .bind(created_after)
    .bind(due_at)
    .fetch_optional(db)
    .await
}

/// E-mails of who decides these requests.
pub async fn deciders<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT DISTINCT u.email FROM users u JOIN user_roles ur ON ur.user_id = u.id \
         JOIN role_permissions rp ON rp.role_id = ur.role_id \
         WHERE rp.permission_key = 'copyright.manage' AND u.status = 'active' LIMIT 20",
    )
    .fetch_all(db)
    .await
}

/// In one state, or waiting for the team; the latest first.
pub async fn list<'e>(
    db: impl PgExecutor<'e>,
    status: Option<ClaimStatus>,
    after: Option<(Timestamp, Uuid)>,
    limit: i64,
) -> sqlx::Result<Vec<Claim>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM copyright_claims k \
         WHERE CASE WHEN $1::text IS NULL THEN {WAITING} ELSE k.status = $1 END \
           AND k.status <> 'unconfirmed' \
           AND ($2::timestamptz IS NULL OR (k.created_at, k.id) < ($2, $3)) \
         ORDER BY k.created_at DESC, k.id DESC LIMIT $4"
    )))
    .bind(status)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1).unwrap_or_default())
    .bind(limit)
    .fetch_all(db)
    .await
}

pub async fn count<'e>(db: impl PgExecutor<'e>, status: Option<ClaimStatus>) -> sqlx::Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM copyright_claims k \
         WHERE CASE WHEN $1::text IS NULL THEN {WAITING} ELSE k.status = $1 END \
           AND k.status <> 'unconfirmed'"
    )))
    .bind(status)
    .fetch_one(db)
    .await
}

/// What keeps this work or chapters of it down.
pub async fn upheld_for_work<'e>(db: impl PgExecutor<'e>, work: Uuid) -> sqlx::Result<Vec<Claim>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM copyright_claims k WHERE k.work_id = $1 AND k.status = 'upheld' \
         ORDER BY k.decided_at DESC, k.id"
    )))
    .bind(work)
    .fetch_all(db)
    .await
}

pub async fn find<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Option<Claim>> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM copyright_claims k WHERE k.id = $1 AND k.status <> 'unconfirmed'"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Locks the work first, so two requests about it are decided one at a time.
pub async fn lock(db: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Claim>> {
    sqlx::query(
        "SELECT 1 FROM works WHERE id = (SELECT work_id FROM copyright_claims WHERE id = $1) FOR UPDATE",
    )
    .bind(id)
    .execute(&mut *db)
    .await?;
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM copyright_claims k \
         WHERE k.id = $1 AND k.status <> 'unconfirmed' FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Records the decision. `settled`: it answers who contested.
pub async fn decide<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    status: ClaimStatus,
    answer: &str,
    by: Option<Uuid>,
    settled: bool,
) -> sqlx::Result<Claim> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE copyright_claims k SET status = $2, answer = $3, decided_by = $4, \
           decided_at = now(), answered_at = NULL, \
           settled_at = CASE WHEN $5 THEN now() ELSE k.settled_at END \
         WHERE k.id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(status)
    .bind(answer)
    .bind(by)
    .bind(settled)
    .fetch_one(db)
    .await
}

pub async fn set_answered<'e>(db: impl PgExecutor<'e>, id: Uuid) -> sqlx::Result<Claim> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE copyright_claims k SET answered_at = now() WHERE k.id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .fetch_one(db)
    .await
}

pub async fn contest<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    text: &str,
    by: Uuid,
) -> sqlx::Result<Claim> {
    sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE copyright_claims k SET contest = $2, contested_by = $3, contested_at = now() \
         WHERE k.id = $1 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(text)
    .bind(by)
    .fetch_one(db)
    .await
}

/// Takes down what the claim is about, and remembers what was public.
/// Returns the chapters readers lost.
pub async fn take_down(db: &mut PgConnection, claim: &Claim) -> sqlx::Result<Vec<Uuid>> {
    let Some(work) = claim.work_id else {
        return Ok(vec![]);
    };
    if claim.chapter_ids.is_empty() {
        sqlx::query(
            "UPDATE copyright_claims SET work_was_public = \
               (SELECT publication_status = 'published' FROM works WHERE id = $2) WHERE id = $1",
        )
        .bind(claim.id)
        .bind(work)
        .execute(&mut *db)
        .await?;
        sqlx::query(
            "UPDATE works SET taken_down = true, publication_status = 'draft', updated_at = now() \
             WHERE id = $1",
        )
        .bind(work)
        .execute(&mut *db)
        .await?;
        return sqlx::query_scalar("SELECT id FROM chapters WHERE work_id = $1")
            .bind(work)
            .fetch_all(db)
            .await;
    }
    sqlx::query(
        "UPDATE copyright_claims SET were_public = ARRAY(SELECT id FROM chapters \
           WHERE id = ANY($2) AND work_id = $3 AND publication_status = 'published') WHERE id = $1",
    )
    .bind(claim.id)
    .bind(&claim.chapter_ids)
    .bind(work)
    .execute(&mut *db)
    .await?;
    sqlx::query_scalar(
        "UPDATE chapters SET taken_down = true, publication_status = 'draft', scheduled_at = NULL, \
           updated_at = now() WHERE id = ANY($1) AND work_id = $2 RETURNING id",
    )
    .bind(&claim.chapter_ids)
    .bind(work)
    .fetch_all(db)
    .await
}

/// Undoes [`take_down`], except for what another upheld claim is about.
/// Call after the claim is no longer upheld.
pub async fn bring_back(db: &mut PgConnection, claim: &Claim) -> sqlx::Result<()> {
    let Some(work) = claim.work_id else {
        return Ok(());
    };
    if claim.chapter_ids.is_empty() {
        sqlx::query(
            "UPDATE works w SET taken_down = false, updated_at = now(), \
               publication_status = CASE WHEN $2 AND w.publication_status = 'draft' \
                 THEN 'published' ELSE w.publication_status END \
             WHERE w.id = $1 AND NOT EXISTS (SELECT 1 FROM copyright_claims k \
               WHERE k.work_id = w.id AND k.status = 'upheld' AND k.chapter_ids = '{}')",
        )
        .bind(work)
        .bind(claim.work_was_public)
        .execute(db)
        .await?;
        return Ok(());
    }
    sqlx::query(
        "UPDATE chapters c SET taken_down = false, updated_at = now(), \
           publication_status = CASE WHEN c.id = ANY($3) THEN 'published' ELSE c.publication_status END \
         WHERE c.id = ANY($1) AND c.work_id = $2 AND NOT EXISTS (SELECT 1 FROM copyright_claims k \
           WHERE k.work_id = $2 AND k.status = 'upheld' AND c.id = ANY(k.chapter_ids))",
    )
    .bind(&claim.chapter_ids)
    .bind(work)
    .bind(&claim.were_public)
    .execute(db)
    .await
    .map(|_| ())
}
