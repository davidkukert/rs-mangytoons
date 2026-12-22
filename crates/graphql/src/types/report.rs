use async_graphql::{Object, SimpleObject, ID};
use domain::report::Report;

use super::enums::{ReportKind, ReportStatus};
use crate::scalars::{id_of, DateTime};

pub struct ReportNode(pub Report);

/// A problem in a chapter reported by a reader.
#[Object(name = "Report")]
impl ReportNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn kind(&self) -> ReportKind {
        self.0.kind.into()
    }
    /// `null`: the whole chapter.
    async fn page_number(&self) -> Option<i32> {
        self.0.page_number
    }
    async fn details(&self) -> &str {
        &self.0.details
    }
    async fn status(&self) -> ReportStatus {
        self.0.status.into()
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn closed_at(&self) -> Option<DateTime> {
        self.0.closed_at
    }
}

/// A chapter and what readers reported about it.
#[derive(SimpleObject)]
pub struct ReportedChapter {
    pub chapter_id: ID,
    pub display_number: String,
    pub title: String,
    pub work_id: ID,
    pub work_title: String,
    /// Reports in the requested state; `reports` has the latest 50.
    pub count: i64,
    pub last_reported_at: DateTime,
    pub reports: Vec<ReportNode>,
}
