use async_graphql::{ComplexObject, Context, Object, SimpleObject, ID};
use uuid::Uuid;

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{load_err, MediaKey},
    scalars::{id_of, DateTime},
    types::content::ImageNode,
};

#[derive(SimpleObject)]
pub struct DashboardTotals {
    pub works_published: i64,
    pub works_draft: i64,
    pub works_archived: i64,
    /// Works in the trash.
    pub works_deleted: i64,
    pub chapters_published: i64,
    pub chapters_draft: i64,
    pub chapters_deleted: i64,
    pub pages: i64,
    /// Bytes of live stored media.
    pub media_bytes: i64,
    /// Soft-deleted media awaiting `api media-gc`.
    pub media_pending_gc: i64,
    pub users_total: i64,
    pub users_active: i64,
    /// Suspended or banned accounts.
    pub users_suspended: i64,
    pub users_new_last_7_days: i64,
    pub readers_active_last_7_days: i64,
    pub sessions_active: i64,
}

#[derive(SimpleObject)]
pub struct DailyActivity {
    /// UTC day, `YYYY-MM-DD`.
    pub day: String,
    pub new_users: i64,
    pub chapters_published: i64,
    pub active_readers: i64,
}

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct TopWork {
    pub id: ID,
    pub title: String,
    pub slug: String,
    pub view_count: i64,
    pub favorites: i64,
    pub last_chapter_at: Option<DateTime>,
    #[graphql(skip)]
    pub cover_media_id: Option<Uuid>,
}

#[ComplexObject]
impl TopWork {
    /// The work's cover (thumbnail in the dashboard table).
    async fn cover(&self, ctx: &Context<'_>) -> GqlResult<Option<ImageNode>> {
        let Some(id) = self.cover_media_id else {
            return Ok(None);
        };
        let media = ctx
            .loaders()
            .catalog
            .load_one(MediaKey(id))
            .await
            .map_err(load_err)?;
        Ok(media.map(|m| ImageNode::signed(ctx.app(), &m)))
    }
}

/// A draft waiting for its scheduled publication.
#[derive(SimpleObject)]
pub struct UpcomingChapter {
    pub id: ID,
    pub work_id: ID,
    pub work_title: String,
    pub display_number: String,
    pub title: String,
    pub scheduled_at: DateTime,
}

#[derive(SimpleObject)]
pub struct AdminDashboard {
    pub totals: DashboardTotals,
    pub activity: Vec<DailyActivity>,
    pub top_works: Vec<TopWork>,
    /// Next 10 scheduled publications, soonest first.
    pub upcoming_chapters: Vec<UpcomingChapter>,
}

#[derive(Default)]
pub struct DashboardQuery;

#[Object]
impl DashboardQuery {
    /// Operational indicators. Requires `dashboard.read`.
    async fn admin_dashboard(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 14, validator(minimum = 1, maximum = 180))] days: i32,
    ) -> GqlResult<AdminDashboard> {
        let d = ctx.app().dashboard(ctx.actor(), days).await.gql()?;
        let t = d.totals;
        Ok(AdminDashboard {
            totals: DashboardTotals {
                works_published: t.works_published,
                works_draft: t.works_draft,
                works_archived: t.works_archived,
                works_deleted: t.works_deleted,
                chapters_published: t.chapters_published,
                chapters_draft: t.chapters_draft,
                chapters_deleted: t.chapters_deleted,
                pages: t.pages,
                media_bytes: t.media_bytes,
                media_pending_gc: t.media_pending_gc,
                users_total: t.users_total,
                users_active: t.users_active,
                users_suspended: t.users_suspended,
                users_new_last_7_days: t.users_new_7d,
                readers_active_last_7_days: t.readers_active_7d,
                sessions_active: t.sessions_active,
            },
            activity: d
                .activity
                .into_iter()
                .map(|a| DailyActivity {
                    day: a.day.to_string(),
                    new_users: a.new_users,
                    chapters_published: a.chapters_published,
                    active_readers: a.active_readers,
                })
                .collect(),
            upcoming_chapters: d
                .upcoming_chapters
                .into_iter()
                .map(|c| UpcomingChapter {
                    id: id_of(c.id),
                    work_id: id_of(c.work_id),
                    work_title: c.work_title,
                    display_number: domain::content::display_number(c.number),
                    title: c.title,
                    scheduled_at: c.scheduled_at,
                })
                .collect(),
            top_works: d
                .top_works
                .into_iter()
                .map(|w| TopWork {
                    id: id_of(w.id),
                    title: w.title,
                    slug: w.slug,
                    view_count: w.view_count,
                    favorites: w.favorites,
                    last_chapter_at: w.last_chapter_at,
                    cover_media_id: w.cover_media_id,
                })
                .collect(),
        })
    }
}
