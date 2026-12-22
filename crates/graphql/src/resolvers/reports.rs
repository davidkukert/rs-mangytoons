use application::{reports as app, PageRequest};
use async_graphql::{Context, InputObject, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id, parse_ids},
    types::{
        enums::{ReportKind, ReportStatus},
        pagination::Connection,
        report::{ReportNode, ReportedChapter},
    },
};

#[derive(Default)]
pub struct ReportQuery;

#[Object]
impl ReportQuery {
    /// Chapters with reports in the given state, the latest reported first.
    /// Requires `reports.manage`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn report_queue(
        &self,
        ctx: &Context<'_>,
        #[graphql(default_with = "ReportStatus::Open")] status: ReportStatus,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ReportedChapter>> {
        let page = ctx
            .app()
            .report_queue(ctx.actor(), status.into(), PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, |(g, reports)| {
            ReportedChapter {
                chapter_id: id_of(g.chapter_id),
                display_number: domain::content::display_number(g.number),
                title: g.title,
                work_id: id_of(g.work_id),
                work_title: g.work_title,
                count: g.count,
                last_reported_at: g.last_at,
                reports: reports.into_iter().map(ReportNode).collect(),
            }
        }))
    }

    /// Requires `reports.manage`.
    async fn open_report_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        ctx.app().open_report_count(ctx.actor()).await.gql()
    }
}

#[derive(InputObject)]
pub struct ReportInput {
    pub chapter_id: ID,
    pub kind: ReportKind,
    /// Omit when it is about the whole chapter.
    pub page_number: Option<i32>,
    /// Required for `OTHER`.
    #[graphql(default, validator(max_length = 500))]
    pub details: String,
}

#[derive(Default)]
pub struct ReportMutation;

#[Object]
impl ReportMutation {
    /// Tells the team about a problem in a chapter. Repeating it while it is
    /// open updates the same report.
    async fn report_problem(&self, ctx: &Context<'_>, input: ReportInput) -> GqlResult<ReportNode> {
        let input = app::ReportInput {
            chapter_id: parse_id(&input.chapter_id, "chapterId")?,
            kind: input.kind.into(),
            page_number: input.page_number,
            details: input.details,
        };
        Ok(ReportNode(
            ctx.app().report_problem(ctx.actor(), input).await.gql()?,
        ))
    }

    /// Closes or reopens up to 100 reports; returns how many changed. Who
    /// reported is notified when it is resolved. Requires `reports.manage`.
    async fn set_report_status(
        &self,
        ctx: &Context<'_>,
        ids: Vec<ID>,
        status: ReportStatus,
    ) -> GqlResult<i64> {
        let ids = parse_ids(Some(&ids), "ids")?;
        Ok(ctx
            .app()
            .set_report_status(ctx.actor(), &ids, status.into())
            .await
            .gql()? as i64)
    }
}
