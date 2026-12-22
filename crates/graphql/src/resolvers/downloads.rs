use async_graphql::{Context, Object, SimpleObject, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id},
};

/// What the browser may go on keeping for offline reading.
#[derive(SimpleObject)]
pub struct DownloadCheck {
    /// End of the subscription; `null`: nothing may stay.
    pub access_until: Option<chrono::DateTime<chrono::Utc>>,
    /// The chapters that may stay, out of the ones asked about.
    pub allowed: Vec<ID>,
}

#[derive(Default)]
pub struct DownloadsQuery;

#[Object]
impl DownloadsQuery {
    /// Whether the caller may keep chapters of the work: subscribers, unless
    /// the work forbids it. The pages come from `GET /downloads/{chapter}/{page}`.
    async fn can_download(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<bool> {
        let id = parse_id(&work_id, "workId")?;
        ctx.app().can_download(ctx.actor(), id).await.gql()
    }

    /// Asked when the reader comes online, with the chapters kept (up to 500).
    async fn check_downloads(
        &self,
        ctx: &Context<'_>,
        chapter_ids: Vec<ID>,
    ) -> GqlResult<DownloadCheck> {
        let ids = chapter_ids
            .iter()
            .map(|id| parse_id(id, "chapterIds"))
            .collect::<Result<Vec<_>, _>>()?;
        let c = ctx.app().check_downloads(ctx.actor(), &ids).await.gql()?;
        Ok(DownloadCheck {
            access_until: c.access_until,
            allowed: c.allowed.into_iter().map(id_of).collect(),
        })
    }

    /// Requires `works.manage`.
    async fn downloads_allowed(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<bool> {
        let id = parse_id(&work_id, "workId")?;
        ctx.app().downloads_allowed(ctx.actor(), id).await.gql()
    }
}

#[derive(Default)]
pub struct DownloadsMutation;

#[Object]
impl DownloadsMutation {
    /// Whether subscribers may keep chapters of the work. Requires
    /// `works.manage`.
    async fn set_downloads_allowed(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        allowed: bool,
    ) -> GqlResult<bool> {
        let id = parse_id(&work_id, "workId")?;
        let app = ctx.app();
        app.set_downloads_allowed(ctx.actor(), id, allowed)
            .await
            .gql()?;
        Ok(true)
    }
}
