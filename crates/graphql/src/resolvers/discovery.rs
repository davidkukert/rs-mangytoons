use application::discovery::{Recommendation, ScheduledChapter};
use async_graphql::{Context, Object};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::DateTime,
    types::work::WorkNode,
};

/// A chapter that will come out. Its title stays out: it could tell what happens.
pub struct ScheduledChapterNode(pub ScheduledChapter);

#[Object(name = "ScheduledChapter")]
impl ScheduledChapterNode {
    async fn work(&self) -> WorkNode {
        WorkNode(self.0.work.clone())
    }
    async fn display_number(&self) -> String {
        domain::content::display_number(self.0.number)
    }
    async fn scheduled_at(&self) -> DateTime {
        self.0.scheduled_at
    }
    /// When everyone can read it, if subscribers read it first.
    async fn free_at(&self) -> Option<DateTime> {
        self.0.free_at
    }
    /// It will be paid at first; with `freeAt` null, with no date to be free.
    async fn paid(&self) -> bool {
        self.0.paid
    }
}

pub struct RecommendationNode(Recommendation);

#[Object(name = "Recommendation")]
impl RecommendationNode {
    async fn work(&self) -> WorkNode {
        WorkNode(self.0.work.clone())
    }
    /// What the caller has that is most like it.
    async fn because(&self) -> WorkNode {
        WorkNode(self.0.because.clone())
    }
    /// The caller read `because`; otherwise it is only in the library or a favorite.
    async fn was_read(&self) -> bool {
        self.0.was_read
    }
}

#[derive(Default)]
pub struct DiscoveryQuery;

#[Object]
impl DiscoveryQuery {
    /// Chapters coming out in the next days, today included (Brasília), of the
    /// works that show it. Public.
    #[graphql(complexity = "20 * child_complexity")]
    async fn release_calendar(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 7, validator(minimum = 1, maximum = 31))] days: i32,
    ) -> GqlResult<Vec<ScheduledChapterNode>> {
        let list = ctx.app().release_calendar(days).await.gql()?;
        Ok(list.into_iter().map(ScheduledChapterNode).collect())
    }

    /// Works like the ones the caller read, saved or favorited, with the
    /// reason. Empty for visitors and for who turned it off.
    #[graphql(complexity = "limit.clamp(1, 50) as usize * child_complexity")]
    async fn recommendations(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 12)] limit: i32,
    ) -> GqlResult<Vec<RecommendationNode>> {
        let list = ctx.app().recommendations(ctx.actor(), limit).await.gql()?;
        Ok(list.into_iter().map(RecommendationNode).collect())
    }
}

#[derive(Default)]
pub struct DiscoveryMutation;

#[Object]
impl DiscoveryMutation {
    /// Whether the caller gets suggestions. On until turned off.
    async fn set_recommendations(&self, ctx: &Context<'_>, enabled: bool) -> GqlResult<bool> {
        ctx.app()
            .set_recommendations(ctx.actor(), enabled)
            .await
            .gql()?;
        Ok(enabled)
    }
}
