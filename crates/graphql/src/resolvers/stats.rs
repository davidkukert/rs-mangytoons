use async_graphql::{Context, Object, SimpleObject, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id},
};

/// One day of Brasília.
#[derive(SimpleObject)]
pub struct StatsDay {
    /// `YYYY-MM-DD`.
    pub day: String,
    /// A person counts once a day for each chapter.
    pub reads: i64,
    pub finishes: i64,
    /// Part of `reads`: without an account.
    pub visitor_reads: i64,
    /// `null` for one work.
    pub new_accounts: Option<i64>,
    /// `null` for one work, or without `billing.manage`.
    pub subscriptions: Option<SubscriptionStats>,
}

#[derive(SimpleObject)]
pub struct SubscriptionStats {
    /// Paid, new or renewed.
    pub sold: i64,
    /// The access that was bought ended, and the person didn't go on.
    pub ended: i64,
    pub refunded: i64,
}

#[derive(SimpleObject)]
pub struct WorkStats {
    pub id: ID,
    pub title: String,
    pub reads: i64,
    pub finishes: i64,
}

#[derive(SimpleObject)]
pub struct ChapterStats {
    pub id: ID,
    pub work_id: ID,
    pub work_title: String,
    pub display_number: String,
    pub title: String,
    pub reads: i64,
    pub finishes: i64,
    /// People with an account who have this as their last chapter for more
    /// than 14 days, with more to read. `null` when not for one work.
    pub stopped: Option<i64>,
}

#[derive(SimpleObject)]
pub struct SiteStats {
    /// Oldest first, with the days without reading.
    pub days: Vec<StatsDay>,
    /// The most read. Empty for one work.
    pub works: Vec<WorkStats>,
    /// The most read, or all of one work, in order.
    pub chapters: Vec<ChapterStats>,
}

#[derive(Default)]
pub struct StatsQuery;

#[Object]
impl StatsQuery {
    /// What is read, only in sums. Requires `stats.view`.
    #[graphql(complexity = "20 + child_complexity")]
    async fn site_stats(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 30, validator(minimum = 1, maximum = 366))] days: i32,
        work_id: Option<ID>,
    ) -> GqlResult<SiteStats> {
        let work = work_id.map(|id| parse_id(&id, "workId")).transpose()?;
        let s = ctx.app().site_stats(ctx.actor(), days, work).await.gql()?;
        Ok(SiteStats {
            days: s
                .days
                .into_iter()
                .map(|d| StatsDay {
                    day: d.day.to_string(),
                    reads: d.reads,
                    finishes: d.finishes,
                    visitor_reads: d.visitor_reads,
                    new_accounts: s
                        .accounts
                        .as_ref()
                        .map(|a| a.get(&d.day).copied().unwrap_or(0)),
                    subscriptions: s.subscriptions.as_ref().map(|m| {
                        let x = m.get(&d.day).cloned().unwrap_or_default();
                        SubscriptionStats {
                            sold: x.sold,
                            ended: x.ended,
                            refunded: x.refunded,
                        }
                    }),
                })
                .collect(),
            works: s
                .works
                .into_iter()
                .map(|w| WorkStats {
                    id: id_of(w.id),
                    title: w.title,
                    reads: w.reads,
                    finishes: w.finishes,
                })
                .collect(),
            chapters: s
                .chapters
                .into_iter()
                .map(|c| ChapterStats {
                    id: id_of(c.id),
                    work_id: id_of(c.work_id),
                    work_title: c.work_title,
                    display_number: domain::content::display_number(c.number),
                    title: c.title,
                    reads: c.reads,
                    finishes: c.finishes,
                    stopped: c.stopped,
                })
                .collect(),
        })
    }
}

#[derive(Default)]
pub struct StatsMutation;

#[Object]
impl StatsMutation {
    /// A visitor opened (or finished) a chapter: adds one to the sums of the
    /// day. Public. Does nothing when signed in, as that is counted with the
    /// reading progress. The browser sends each only once a day.
    async fn count_reading(
        &self,
        ctx: &Context<'_>,
        chapter_id: ID,
        #[graphql(default)] finished: bool,
    ) -> GqlResult<bool> {
        let id = parse_id(&chapter_id, "chapterId")?;
        ctx.app()
            .count_visitor_reading(ctx.actor(), id, finished)
            .await
            .gql()?;
        Ok(true)
    }
}
