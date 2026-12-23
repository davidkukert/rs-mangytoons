use std::collections::HashMap;

use domain::source::WorkSource;
use sqlx::PgExecutor;
use uuid::Uuid;

/// Only what is on. A source this version doesn't know is ignored.
pub async fn enabled<'e>(db: impl PgExecutor<'e>) -> sqlx::Result<Vec<WorkSource>> {
    let on: Vec<String> =
        sqlx::query_scalar("SELECT source FROM work_source_settings WHERE enabled ORDER BY source")
            .fetch_all(db)
            .await?;
    Ok(on.iter().filter_map(|s| s.parse().ok()).collect())
}

/// Whether something changed.
pub async fn set_enabled<'e>(
    db: impl PgExecutor<'e>,
    source: WorkSource,
    enabled: bool,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE work_source_settings SET enabled = $2 WHERE source = $1 AND enabled <> $2",
    )
    .bind(source)
    .bind(enabled)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn link<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
    source: WorkSource,
    external_id: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO work_sources (work_id, source, external_id) VALUES ($1, $2, $3) \
         ON CONFLICT (work_id, source) DO UPDATE SET external_id = EXCLUDED.external_id",
    )
    .bind(work_id)
    .bind(source)
    .bind(external_id)
    .execute(db)
    .await
    .map(|_| ())
}

/// Whether there was a link.
pub async fn unlink<'e>(
    db: impl PgExecutor<'e>,
    work_id: Uuid,
    source: WorkSource,
) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM work_sources WHERE work_id = $1 AND source = $2")
        .bind(work_id)
        .bind(source)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

/// Where the data of each work came from: source and id there.
pub async fn of_works<'e>(
    db: impl PgExecutor<'e>,
    work_ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Vec<(WorkSource, String)>>> {
    let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT work_id, source, external_id FROM work_sources WHERE work_id = ANY($1) ORDER BY source",
    )
    .bind(work_ids)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<Uuid, Vec<_>> = HashMap::new();
    for (work, source, id) in rows {
        // one this version doesn't know is ignored
        if let Ok(source) = source.parse() {
            out.entry(work).or_default().push((source, id));
        }
    }
    Ok(out)
}

/// A work of this catalog that may be the one being imported.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Lookalike {
    pub id: Uuid,
    pub title: String,
    /// Came from this very page of the source.
    pub is_same: bool,
    pub is_deleted: bool,
}

/// `titles` in lower case.
pub async fn lookalikes<'e>(
    db: impl PgExecutor<'e>,
    source: WorkSource,
    external_id: &str,
    titles: &[String],
) -> sqlx::Result<Vec<Lookalike>> {
    sqlx::query_as(
        "SELECT * FROM ( \
           SELECT w.id, w.title, w.deleted_at IS NOT NULL AS is_deleted, \
             EXISTS (SELECT 1 FROM work_sources s WHERE s.work_id = w.id \
                     AND s.source = $1 AND s.external_id = $2) AS is_same, \
             (SELECT max(GREATEST(similarity(lower(w.title), t), \
                CASE WHEN t = lower(w.title) OR t = ANY (SELECT lower(a) FROM unnest(w.alt_titles) a) \
                     THEN 1 ELSE 0 END)) FROM unnest($3::text[]) t) AS likeness \
           FROM works w) x \
         WHERE x.is_same OR (x.likeness >= 0.6 AND NOT x.is_deleted) \
         ORDER BY x.is_same DESC, x.likeness DESC, x.title LIMIT 5",
    )
    .bind(source)
    .bind(external_id)
    .bind(titles)
    .fetch_all(db)
    .await
}

/// Id, name and other names of every live creator, to match people by name.
pub async fn creator_names<'e>(
    db: impl PgExecutor<'e>,
) -> sqlx::Result<Vec<(Uuid, String, Vec<String>)>> {
    sqlx::query_as(
        "SELECT id, name, alt_names FROM creators WHERE deleted_at IS NULL ORDER BY created_at, id",
    )
    .fetch_all(db)
    .await
}
