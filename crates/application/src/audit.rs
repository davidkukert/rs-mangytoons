//! Audit trail helpers and queries.

use chrono::{DateTime, Utc};
use domain::{audit::AuditLog, Permission};
use infrastructure::repos::{
    self,
    audit::{AuditQuery, NewAuditLog},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    pagination::{encode_cursor, Page, PageRequest},
    Actor, App, AppResult,
};

/// Records an administrative action. Call inside the transaction that
/// performs the change so both commit (or roll back) together.
pub async fn record<'e>(
    db: impl sqlx_exec::Executor<'e>,
    actor: &Actor,
    action: &str,
    entity_type: &str,
    entity_id: Option<Uuid>,
    changes: serde_json::Value,
) -> AppResult<()> {
    repos::audit::insert(
        db,
        &NewAuditLog {
            actor_id: actor.user_id,
            action,
            entity_type,
            entity_id,
            changes,
            request_id: actor.request_id.as_deref(),
        },
    )
    .await?;
    Ok(())
}

/// Executor alias so callers need not name `sqlx`.
pub mod sqlx_exec {
    pub use infrastructure::db::PgExecutor as Executor;
}

#[derive(Debug, Clone, Default)]
pub struct AuditFilter {
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub actor_id: Option<Uuid>,
    pub action: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct AuditCursor(DateTime<Utc>, Uuid);

impl App {
    pub async fn audit_logs(
        &self,
        actor: &Actor,
        filter: AuditFilter,
        page: PageRequest,
    ) -> AppResult<Page<AuditLog>> {
        actor.require(Permission::AuditRead)?;
        let size = page.size()?;
        let q = AuditQuery {
            entity_type: filter.entity_type,
            entity_id: filter.entity_id,
            actor_id: filter.actor_id,
            action: filter.action,
            after: page.cursor::<AuditCursor>()?.map(|c| (c.0, c.1)),
            limit: size + 1,
        };
        // the page and the total are independent: one round trip of latency
        let mut count_q = q.clone();
        count_q.after = None;
        let (rows, total) = tokio::try_join!(
            repos::audit::search(&self.db, &q),
            repos::audit::count(&self.db, &count_q),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |r| encode_cursor(&AuditCursor(r.created_at, r.id)),
            |r| r,
        ))
    }
}
