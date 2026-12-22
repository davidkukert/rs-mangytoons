//! Problems in chapters reported by readers, and the queue to fix them.

use std::collections::HashMap;

use domain::{
    report::{Report, ReportKind, ReportStatus, MAX_DETAILS},
    validation::validate_len,
    Permission,
};
use infrastructure::repos::{
    self,
    reports::{NewReport, ReportGroup},
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest, TimeCursor, MAX_PAGE_SIZE},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

/// Reports loaded with each chapter of the queue (its count is always exact).
pub const REPORTS_PER_CHAPTER: i64 = 50;

pub struct ReportInput {
    pub chapter_id: Uuid,
    pub kind: ReportKind,
    pub page_number: Option<i32>,
    pub details: String,
}

impl App {
    /// Repeating an open report (same problem on the same page) updates it.
    pub async fn report_problem(&self, actor: &Actor, input: ReportInput) -> AppResult<Report> {
        let user = actor.require_user()?;
        let chapter = self
            .get_chapter(actor, input.chapter_id)
            .await?
            .ok_or(AppError::NotFound("chapter"))?;
        let details = input.details.trim();
        validate_len("details", details, 0, MAX_DETAILS)?;
        if input.kind == ReportKind::Other && details.is_empty() {
            return Err(AppError::validation("details", "describe the problem"));
        }
        if let Some(n) = input.page_number {
            if n < 1 || n > chapter.page_count.max(1) {
                return Err(AppError::validation("pageNumber", "no such page"));
            }
        }
        self.rate_limiter
            .hit(&format!("report:{user}"), policy::REPORTS_PER_USER)?;
        Ok(repos::reports::upsert(
            &self.db,
            &NewReport {
                id: domain::new_id(),
                user_id: user,
                work_id: chapter.work_id,
                chapter_id: chapter.id,
                kind: input.kind,
                page_number: input.page_number,
                details,
            },
        )
        .await?)
    }

    /// Chapters with reports in the given state, the latest reported first.
    pub async fn report_queue(
        &self,
        actor: &Actor,
        status: ReportStatus,
        page: PageRequest,
    ) -> AppResult<Page<(ReportGroup, Vec<Report>)>> {
        actor.require(Permission::ReportsManage)?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (groups, (total, _)) = tokio::try_join!(
            repos::reports::groups(&self.db, status, after, size + 1),
            repos::reports::totals(&self.db, status),
        )?;
        let ids: Vec<Uuid> = groups.iter().map(|g| g.chapter_id).collect();
        let mut reports: HashMap<Uuid, Vec<Report>> =
            repos::reports::for_chapters(&self.db, &ids, status, REPORTS_PER_CHAPTER).await?;
        Ok(Page::from_rows(
            groups,
            size,
            total,
            |g| encode_cursor(&TimeCursor(g.last_at, g.chapter_id)),
            |g| {
                let list = reports.remove(&g.chapter_id).unwrap_or_default();
                (g, list)
            },
        ))
    }

    pub async fn open_report_count(&self, actor: &Actor) -> AppResult<i64> {
        actor.require(Permission::ReportsManage)?;
        Ok(repos::reports::totals(&self.db, ReportStatus::Open)
            .await?
            .1)
    }

    /// Closes or reopens reports. Who reported is told when it is resolved.
    /// Returns how many changed: of two people closing the same one, only the
    /// first counts.
    pub async fn set_report_status(
        &self,
        actor: &Actor,
        ids: &[Uuid],
        status: ReportStatus,
    ) -> AppResult<usize> {
        actor.require(Permission::ReportsManage)?;
        if ids.is_empty() || ids.len() > MAX_PAGE_SIZE as usize {
            return Err(AppError::validation(
                "ids",
                &format!("provide 1 to {MAX_PAGE_SIZE} ids"),
            ));
        }
        let mut tx = self.db.begin().await?;
        let changed = repos::reports::set_status(&mut *tx, ids, status, actor.user_id)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict("the same problem was reported again and is open".into())
                } else {
                    e.into()
                }
            })?;
        let mut by_chapter: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
        for r in &changed {
            by_chapter.entry(r.chapter_id).or_default().push(r.id);
        }
        let action = match status {
            ReportStatus::Open => "report.reopened",
            ReportStatus::Resolved => "report.resolved",
            ReportStatus::Rejected => "report.rejected",
        };
        for (chapter, reports) in by_chapter {
            audit::record(
                &mut *tx,
                actor,
                action,
                "chapter",
                Some(chapter),
                json!({ "reports": reports }),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(changed.len())
    }
}
