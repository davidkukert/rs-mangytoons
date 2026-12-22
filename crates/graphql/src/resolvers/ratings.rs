use async_graphql::{Context, Object, SimpleObject, ID};
use domain::rating;

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id},
    types::{library::LibraryCounts, work::WorkNode},
};

/// Readers of one published chapter.
#[derive(SimpleObject)]
pub struct ChapterInsight {
    pub id: ID,
    pub display_number: String,
    pub title: String,
    /// Who opened the chapter.
    pub readers: i64,
    /// Who read it to the end.
    pub finished: i64,
    /// Who last read here, over 14 days ago, with more left to read.
    pub stopped: i64,
}

/// How a work is doing with readers.
#[derive(SimpleObject)]
pub struct WorkInsights {
    pub readers: i64,
    pub readers_last_30_days: i64,
    pub view_count: i64,
    pub favorites: i64,
    pub library: LibraryCounts,
    pub rating_count: i64,
    /// Also with few ratings, unlike `Work.ratingAverage`.
    pub rating_average: Option<f64>,
    /// Number of ratings of each score, from 1 to 10.
    pub rating_distribution: Vec<i64>,
    /// Published chapters in reading order.
    pub chapters: Vec<ChapterInsight>,
}

#[derive(Default)]
pub struct RatingQuery;

#[Object]
impl RatingQuery {
    /// Readers, drop-off, favorites and ratings of a work. Requires
    /// `dashboard.read`.
    async fn work_insights(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<WorkInsights> {
        let i = ctx
            .app()
            .work_insights(ctx.actor(), parse_id(&work_id, "workId")?)
            .await
            .gql()?;
        let t = i.totals;
        Ok(WorkInsights {
            readers: t.readers,
            readers_last_30_days: t.readers_30d,
            view_count: i.work.view_count,
            favorites: t.favorites,
            library: LibraryCounts {
                total: t.reading + t.plan_to_read + t.completed + t.on_hold + t.dropped,
                reading: t.reading,
                plan_to_read: t.plan_to_read,
                completed: t.completed,
                on_hold: t.on_hold,
                dropped: t.dropped,
            },
            rating_count: i.work.rating_count,
            rating_average: rating::average(i.work.rating_sum, i.work.rating_count),
            rating_distribution: i.distribution,
            chapters: i
                .chapters
                .into_iter()
                .map(|c| ChapterInsight {
                    id: id_of(c.id),
                    display_number: domain::content::display_number(c.number),
                    title: c.title,
                    readers: c.readers,
                    finished: c.finished,
                    stopped: c.stopped,
                })
                .collect(),
        })
    }
}

#[derive(Default)]
pub struct RatingMutation;

#[Object]
impl RatingMutation {
    /// Rates a work from 1 to 10, or changes the rating. New ratings need a
    /// finished chapter of the work (`CONFLICT` otherwise).
    async fn rate_work(&self, ctx: &Context<'_>, work_id: ID, score: i32) -> GqlResult<WorkNode> {
        let id = parse_id(&work_id, "workId")?;
        Ok(WorkNode(
            ctx.app().rate_work(ctx.actor(), id, score).await.gql()?,
        ))
    }

    /// Removes the signed-in user's rating (idempotent).
    async fn remove_rating(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<WorkNode> {
        let id = parse_id(&work_id, "workId")?;
        Ok(WorkNode(
            ctx.app().remove_rating(ctx.actor(), id).await.gql()?,
        ))
    }
}
