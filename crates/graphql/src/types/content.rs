use application::{
    content::{PageView, SignedVariant},
    App,
};
use async_graphql::{Context, Object, SimpleObject, ID};
use domain::content::{Chapter, Media, Volume};

use super::enums::ChapterStatus;
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, DateTime},
};

/// A stored image with a temporary, signed URL.
#[derive(SimpleObject)]
#[graphql(name = "Image")]
pub struct ImageNode {
    pub id: ID,
    /// Signed URL; valid for at least the configured TTL (default 1 h).
    pub url: String,
    pub width: i32,
    pub height: i32,
    pub content_type: String,
    pub byte_size: i64,
    /// Smaller copies, narrowest first. Covers: JPEG, 160, 320 and 640 px wide.
    /// Pages: WebP, 720 and 1080 px wide, only the ones clearly lighter
    /// than the original, a few seconds after the upload. Images from before
    /// the copies existed have none until `api media-variants` runs.
    pub variants: Vec<ImageVariantNode>,
}

/// A resized copy of an image.
#[derive(SimpleObject)]
#[graphql(name = "ImageVariant")]
pub struct ImageVariantNode {
    /// Signed URL, like `Image.url`.
    pub url: String,
    pub width: i32,
    pub height: i32,
}

impl ImageNode {
    pub fn new(media: &Media, url: String, variants: Vec<SignedVariant>) -> Self {
        Self {
            id: id_of(media.id),
            url,
            width: media.width,
            height: media.height,
            content_type: media.content_type.clone(),
            byte_size: media.byte_size,
            variants: variants
                .into_iter()
                .map(|v| ImageVariantNode {
                    url: v.url,
                    width: v.width,
                    height: v.height,
                })
                .collect(),
        }
    }

    /// Signs the original and its copies.
    pub fn signed(app: &App, media: &Media) -> Self {
        Self::new(media, app.media_url(media), app.variant_urls(media))
    }
}

#[derive(SimpleObject)]
#[graphql(name = "Page")]
pub struct PageNode {
    pub id: ID,
    /// 1-based position in the chapter.
    pub number: i32,
    pub image: ImageNode,
}

impl From<PageView> for PageNode {
    fn from(p: PageView) -> Self {
        Self {
            id: id_of(p.id),
            number: p.number,
            image: ImageNode::new(&p.media, p.url, p.variants),
        }
    }
}

pub struct VolumeNode(pub Volume);

#[Object(name = "Volume")]
impl VolumeNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn work_id(&self) -> ID {
        id_of(self.0.work_id)
    }
    async fn number(&self) -> i32 {
        self.0.number
    }
    async fn title(&self) -> &str {
        &self.0.title
    }
    async fn deleted_at(&self) -> Option<DateTime> {
        self.0.deleted_at
    }
}

pub struct ChapterNode(pub Chapter);

#[Object(name = "Chapter")]
impl ChapterNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn work_id(&self) -> ID {
        id_of(self.0.work_id)
    }
    async fn volume_id(&self) -> Option<ID> {
        self.0.volume_id.map(id_of)
    }
    /// Chapter number (may be fractional, e.g. 10.5).
    async fn number(&self) -> f64 {
        self.0.number
    }
    /// Human friendly number: `12` or `12.5`.
    async fn display_number(&self) -> String {
        self.0.display_number()
    }
    async fn title(&self) -> &str {
        &self.0.title
    }
    async fn language(&self) -> &str {
        &self.0.language
    }
    /// Reading order within the work (1-based).
    async fn position(&self) -> i32 {
        self.0.position
    }
    async fn publication_status(&self) -> ChapterStatus {
        self.0.publication_status.into()
    }
    async fn page_count(&self) -> i32 {
        self.0.page_count
    }
    async fn published_at(&self) -> Option<DateTime> {
        self.0.published_at
    }
    /// When this draft will be published automatically (`null`: not scheduled).
    async fn scheduled_at(&self) -> Option<DateTime> {
        self.0.scheduled_at
    }
    /// When everyone will read it, if it is `paid` and has a date.
    async fn free_at(&self) -> Option<DateTime> {
        self.0.free_at.filter(|f| *f > chrono::Utc::now())
    }
    /// Not free for everyone (yet): for subscribers and whoever opens it.
    async fn paid(&self) -> bool {
        self.0.is_paid()
    }
    /// `paid`, and the viewer can't read it.
    async fn locked(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        if !self.0.is_paid() || ctx.actor().has(domain::Permission::ChaptersManage) {
            return Ok(false);
        }
        let Some(loader) = &ctx.loaders().viewer else {
            return Ok(true);
        };
        let open = loader
            .load_one(crate::loaders::ViewerOpenKey(self.0.id))
            .await
            .map_err(crate::loaders::load_err)?;
        Ok(open.is_none())
    }
    /// Coins to open it for good, while `paid` (`null`: only subscribers).
    async fn coins(&self, ctx: &Context<'_>) -> GqlResult<Option<i32>> {
        if !self.0.is_paid() {
            return Ok(None);
        }
        ctx.loaders()
            .catalog
            .load_one(crate::loaders::WorkCoinsKey(self.0.work_id))
            .await
            .map_err(crate::loaders::load_err)
    }
    /// Who translated it, in the order they were credited.
    async fn groups(&self, ctx: &Context<'_>) -> GqlResult<Vec<super::group::GroupNode>> {
        let list = ctx
            .loaders()
            .catalog
            .load_one(crate::loaders::ChapterGroupsKey(self.0.id))
            .await
            .map_err(crate::loaders::load_err)?
            .unwrap_or_default();
        Ok(super::group::visible(ctx, list))
    }
    /// The last time a group sent it. `null` for who is not in the group nor
    /// has `groups.manage` or `chapters.manage`.
    async fn review(&self, ctx: &Context<'_>) -> GqlResult<Option<super::group::ReviewNode>> {
        let actor = ctx.actor();
        let staff = actor.has(domain::Permission::ChaptersManage)
            || actor.has(domain::Permission::GroupsManage);
        if !staff && actor.groups.is_empty() {
            return Ok(None);
        }
        let found = ctx
            .loaders()
            .catalog
            .load_one(crate::loaders::ChapterReviewKey(self.0.id))
            .await
            .map_err(crate::loaders::load_err)?;
        Ok(found
            .filter(|r| staff || actor.works_in(r.group_id))
            .map(super::group::ReviewNode))
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn updated_at(&self) -> DateTime {
        self.0.updated_at
    }
    async fn deleted_at(&self) -> Option<DateTime> {
        self.0.deleted_at
    }
    /// Pages with signed image URLs, in order. Empty while `locked`.
    #[graphql(complexity = "50 * child_complexity")]
    async fn pages(&self, ctx: &Context<'_>) -> GqlResult<Vec<PageNode>> {
        let pages = ctx.app().chapter_pages(ctx.actor(), &self.0).await.gql()?;
        Ok(pages.into_iter().map(Into::into).collect())
    }
    /// The signed-in user's reading state for this chapter (`null` when
    /// anonymous or never opened).
    async fn read_state(
        &self,
        ctx: &Context<'_>,
    ) -> GqlResult<Option<super::library::ChapterReadStateNode>> {
        let Some(loader) = &ctx.loaders().viewer else {
            return Ok(None);
        };
        let h = loader
            .load_one(crate::loaders::ViewerChapterKey(self.0.id))
            .await
            .map_err(crate::loaders::load_err)?;
        Ok(h.map(Into::into))
    }
    async fn previous(&self, ctx: &Context<'_>) -> GqlResult<Option<ChapterNode>> {
        Ok(ctx
            .app()
            .adjacent_chapter(ctx.actor(), &self.0, false)
            .await
            .gql()?
            .map(ChapterNode))
    }
    async fn next(&self, ctx: &Context<'_>) -> GqlResult<Option<ChapterNode>> {
        Ok(ctx
            .app()
            .adjacent_chapter(ctx.actor(), &self.0, true)
            .await
            .gql()?
            .map(ChapterNode))
    }
    /// Batched through the work loader (lists of chapters reuse one query).
    async fn work(&self, ctx: &Context<'_>) -> GqlResult<Option<super::work::WorkNode>> {
        super::library::visible_work(ctx, self.0.work_id).await
    }
}
