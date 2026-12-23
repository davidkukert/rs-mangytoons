use async_graphql::{Context, Object, ID};
use base64::{engine::general_purpose::STANDARD, Engine};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::parse_id,
    types::source::{
        SourceCoverImage, SourceProblem, SourceSearchResult, SourceWorkResult, WorkSource,
        WorkSourceInput, WorkSourceSetting,
    },
};

#[derive(Default)]
pub struct SourceQuery;

#[Object]
impl SourceQuery {
    /// Public catalogs and whether they are on. Requires `works.manage` or
    /// `sources.manage`.
    async fn work_sources(&self, ctx: &Context<'_>) -> GqlResult<Vec<WorkSourceSetting>> {
        let list = ctx.app().work_sources(ctx.actor()).await.gql()?;
        Ok(list
            .into_iter()
            .map(|(source, enabled)| WorkSourceSetting {
                source: source.into(),
                enabled,
            })
            .collect())
    }

    /// Looks for a work by name, or by the link of its page in any source.
    /// Requires `works.manage`, like the next two.
    #[graphql(complexity = "50 + child_complexity")]
    async fn search_work_source(
        &self,
        ctx: &Context<'_>,
        source: WorkSource,
        #[graphql(validator(max_length = 300))] text: String,
    ) -> GqlResult<SourceSearchResult> {
        let (source, r) = ctx
            .app()
            .search_work_source(ctx.actor(), source.into(), &text)
            .await
            .gql()?;
        Ok(SourceSearchResult {
            source: source.into(),
            hits: r.hits.into_iter().map(Into::into).collect(),
            problem: r.problem.map(Into::into),
        })
    }

    /// What the source says about a work. Nothing is saved.
    #[graphql(complexity = "50 + child_complexity")]
    async fn source_work(
        &self,
        ctx: &Context<'_>,
        source: WorkSource,
        #[graphql(validator(max_length = 18))] external_id: String,
    ) -> GqlResult<SourceWorkResult> {
        let r = ctx
            .app()
            .source_work(ctx.actor(), source.into(), &external_id)
            .await
            .gql()?;
        Ok(match r {
            Ok(p) => SourceWorkResult {
                work: Some(p.into()),
                problem: None,
            },
            Err(p) => SourceWorkResult {
                work: None,
                problem: Some(p.into()),
            },
        })
    }

    /// The cover in the source, to be looked at and sent with the work. Also
    /// requires `media.upload`. `null` when it can't be read.
    #[graphql(complexity = "50 + child_complexity")]
    async fn source_cover(
        &self,
        ctx: &Context<'_>,
        source: WorkSource,
        #[graphql(validator(max_length = 18))] external_id: String,
    ) -> GqlResult<Option<SourceCoverImage>> {
        let c = ctx
            .app()
            .source_cover(ctx.actor(), source.into(), &external_id)
            .await
            .gql()?;
        Ok(c.map(|c| SourceCoverImage {
            content_type: c.content_type.into(),
            base64: STANDARD.encode(c.bytes),
        }))
    }
}

#[derive(Default)]
pub struct SourceMutation;

#[Object]
impl SourceMutation {
    /// Requires `sources.manage`.
    async fn set_work_source(
        &self,
        ctx: &Context<'_>,
        source: WorkSource,
        enabled: bool,
    ) -> GqlResult<bool> {
        ctx.app()
            .set_work_source(ctx.actor(), source.into(), enabled)
            .await
            .gql()?;
        Ok(true)
    }

    /// Says that a work here is that one there, and credits it. The data of the
    /// work doesn't change. Requires `works.manage`. Returns why not, if so.
    async fn link_work_source(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        link: WorkSourceInput,
    ) -> GqlResult<Option<SourceProblem>> {
        let p = ctx
            .app()
            .link_work_source(
                ctx.actor(),
                parse_id(&work_id, "workId")?,
                link.source.into(),
                &link.external_id,
            )
            .await
            .gql()?;
        Ok(p.map(Into::into))
    }

    /// Requires `works.manage`.
    async fn unlink_work_source(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        source: WorkSource,
    ) -> GqlResult<bool> {
        ctx.app()
            .unlink_work_source(ctx.actor(), parse_id(&work_id, "workId")?, source.into())
            .await
            .gql()?;
        Ok(true)
    }
}
