use application::content::{ChapterInput, UploadFile};
use async_graphql::{Context, InputObject, MaybeUndefined, Object, Upload, ID};
use domain::content::ChapterStatus;

use crate::{
    context::CtxExt,
    error::{invalid, GqlResult, ResultExt},
    scalars::{parse_id, parse_ids, DateTime},
    types::{
        content::{ChapterNode, PageNode, VolumeNode},
        work::WorkNode,
    },
};

#[derive(Default)]
pub struct ContentQuery;

#[Object]
impl ContentQuery {
    /// A chapter visible to the caller (published chapter of a public work, or
    /// any chapter for `chapters.manage`).
    async fn chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<Option<ChapterNode>> {
        Ok(ctx
            .app()
            .get_chapter(ctx.actor(), parse_id(&id, "id")?)
            .await
            .gql()?
            .map(ChapterNode))
    }
}

#[derive(InputObject)]
pub struct VolumeInput {
    pub number: Option<i32>,
    #[graphql(validator(max_length = 300))]
    pub title: Option<String>,
}

#[derive(InputObject)]
pub struct ChapterInputGql {
    /// Required on creation. May be fractional (10.5).
    pub number: Option<f64>,
    #[graphql(validator(max_length = 300))]
    pub title: Option<String>,
    /// Language code; default `pt-BR`.
    #[graphql(validator(max_length = 16))]
    pub language: Option<String>,
    /// `null` detaches the chapter from its volume.
    pub volume_id: MaybeUndefined<ID>,
}

impl ChapterInputGql {
    fn into_input(self) -> GqlResult<ChapterInput> {
        let volume_id = match self.volume_id {
            MaybeUndefined::Undefined => None,
            MaybeUndefined::Null => Some(None),
            MaybeUndefined::Value(id) => Some(Some(parse_id(&id, "volumeId")?)),
        };
        Ok(ChapterInput {
            volume_id,
            number: self.number,
            title: self.title,
            language: self.language,
        })
    }
}

/// Collects uploaded files (already buffered by the multipart parser, which
/// enforces the per-file and per-request size limits).
pub(super) fn read_uploads(ctx: &Context<'_>, files: Vec<Upload>) -> GqlResult<Vec<UploadFile>> {
    files
        .into_iter()
        .map(|f| {
            let v = f
                .value(ctx)
                .map_err(|_| invalid("files", "unreadable upload"))?;
            Ok(UploadFile {
                filename: Some(v.filename),
                bytes: v.content.to_vec(),
            })
        })
        .collect()
}

#[derive(Default)]
pub struct ContentMutation;

#[Object]
impl ContentMutation {
    /// Requires `chapters.manage`.
    async fn create_volume(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        input: VolumeInput,
    ) -> GqlResult<VolumeNode> {
        let wid = parse_id(&work_id, "workId")?;
        Ok(VolumeNode(
            ctx.app()
                .save_volume(ctx.actor(), Some(wid), None, input.number, input.title)
                .await
                .gql()?,
        ))
    }

    async fn update_volume(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: VolumeInput,
    ) -> GqlResult<VolumeNode> {
        let id = parse_id(&id, "id")?;
        Ok(VolumeNode(
            ctx.app()
                .save_volume(ctx.actor(), None, Some(id), input.number, input.title)
                .await
                .gql()?,
        ))
    }

    async fn delete_volume(&self, ctx: &Context<'_>, id: ID) -> GqlResult<VolumeNode> {
        Ok(VolumeNode(
            ctx.app()
                .set_volume_deleted(ctx.actor(), parse_id(&id, "id")?, true)
                .await
                .gql()?,
        ))
    }

    async fn restore_volume(&self, ctx: &Context<'_>, id: ID) -> GqlResult<VolumeNode> {
        Ok(VolumeNode(
            ctx.app()
                .set_volume_deleted(ctx.actor(), parse_id(&id, "id")?, false)
                .await
                .gql()?,
        ))
    }

    /// Creates a draft chapter at the end of the reading order. Requires
    /// `chapters.manage`. With `groupId`, it is credited to that group and
    /// enters by its number: for people of the group, in a work it translates.
    async fn create_chapter(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        group_id: Option<ID>,
        input: ChapterInputGql,
    ) -> GqlResult<ChapterNode> {
        let wid = parse_id(&work_id, "workId")?;
        let group = group_id
            .as_ref()
            .map(|id| parse_id(id, "groupId"))
            .transpose()?;
        Ok(ChapterNode(
            ctx.app()
                .create_chapter(ctx.actor(), wid, group, input.into_input()?)
                .await
                .gql()?,
        ))
    }

    async fn update_chapter(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: ChapterInputGql,
    ) -> GqlResult<ChapterNode> {
        let id = parse_id(&id, "id")?;
        Ok(ChapterNode(
            ctx.app()
                .update_chapter(ctx.actor(), id, input.into_input()?)
                .await
                .gql()?,
        ))
    }

    /// Requires `works.publish`; the chapter must have pages.
    async fn publish_chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<ChapterNode> {
        let id = parse_id(&id, "id")?;
        Ok(ChapterNode(
            ctx.app()
                .set_chapter_status(ctx.actor(), id, ChapterStatus::Published)
                .await
                .gql()?,
        ))
    }

    /// Schedules (or reschedules) the publication of a draft that has pages.
    /// Requires `works.publish`; `at` must be in the future.
    async fn schedule_chapter(
        &self,
        ctx: &Context<'_>,
        id: ID,
        at: DateTime,
    ) -> GqlResult<ChapterNode> {
        let id = parse_id(&id, "id")?;
        Ok(ChapterNode(
            ctx.app()
                .schedule_chapter(ctx.actor(), id, at)
                .await
                .gql()?,
        ))
    }

    /// Cancels the scheduled publication; the chapter stays a draft.
    async fn unschedule_chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<ChapterNode> {
        let id = parse_id(&id, "id")?;
        Ok(ChapterNode(
            ctx.app().unschedule_chapter(ctx.actor(), id).await.gql()?,
        ))
    }

    async fn unpublish_chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<ChapterNode> {
        let id = parse_id(&id, "id")?;
        Ok(ChapterNode(
            ctx.app()
                .set_chapter_status(ctx.actor(), id, ChapterStatus::Draft)
                .await
                .gql()?,
        ))
    }

    /// Soft delete.
    async fn delete_chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<ChapterNode> {
        Ok(ChapterNode(
            ctx.app()
                .set_chapter_deleted(ctx.actor(), parse_id(&id, "id")?, true)
                .await
                .gql()?,
        ))
    }

    async fn restore_chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<ChapterNode> {
        Ok(ChapterNode(
            ctx.app()
                .set_chapter_deleted(ctx.actor(), parse_id(&id, "id")?, false)
                .await
                .gql()?,
        ))
    }

    /// Sets the reading order; must list every (non-deleted) chapter of the work.
    async fn reorder_chapters(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        #[graphql(validator(max_items = 5000))] chapter_ids: Vec<ID>,
    ) -> GqlResult<Vec<ChapterNode>> {
        let wid = parse_id(&work_id, "workId")?;
        let ids = parse_ids(Some(&chapter_ids), "chapterIds")?;
        Ok(ctx
            .app()
            .reorder_chapters(ctx.actor(), wid, &ids)
            .await
            .gql()?
            .into_iter()
            .map(ChapterNode)
            .collect())
    }

    /// Appends pages (multipart upload, in order). JPEG, PNG, WebP, GIF, AVIF,
    /// TIFF or BMP, converted to WebP before the answer; the real file type,
    /// size and dimensions are validated. Requires `chapters.manage` and
    /// `media.upload`. Fails with `UPLOAD_TOO_SLOW`, keeping nothing, when the
    /// images take too long to convert: send fewer at a time.
    /// With `expectedPageCount`, fails with `CONFLICT` unless the chapter has
    /// exactly that many pages, so a request can be repeated safely when its
    /// response was lost.
    async fn upload_pages(
        &self,
        ctx: &Context<'_>,
        chapter_id: ID,
        #[graphql(validator(max_items = 200))] files: Vec<Upload>,
        expected_page_count: Option<i32>,
    ) -> GqlResult<Vec<PageNode>> {
        let cid = parse_id(&chapter_id, "chapterId")?;
        let files = read_uploads(ctx, files)?;
        let pages = ctx
            .app()
            .upload_pages(ctx.actor(), cid, files, expected_page_count)
            .await
            .gql()?;
        Ok(pages.into_iter().map(Into::into).collect())
    }

    /// Sets the page order; must list every page of the chapter.
    async fn reorder_pages(
        &self,
        ctx: &Context<'_>,
        chapter_id: ID,
        #[graphql(validator(max_items = 1000))] page_ids: Vec<ID>,
    ) -> GqlResult<Vec<PageNode>> {
        let cid = parse_id(&chapter_id, "chapterId")?;
        let ids = parse_ids(Some(&page_ids), "pageIds")?;
        Ok(ctx
            .app()
            .reorder_pages(ctx.actor(), cid, &ids)
            .await
            .gql()?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Removes pages (bulk) and renumbers the rest.
    async fn delete_pages(
        &self,
        ctx: &Context<'_>,
        chapter_id: ID,
        #[graphql(validator(max_items = 1000))] page_ids: Vec<ID>,
    ) -> GqlResult<Vec<PageNode>> {
        let cid = parse_id(&chapter_id, "chapterId")?;
        let ids = parse_ids(Some(&page_ids), "pageIds")?;
        Ok(ctx
            .app()
            .delete_pages(ctx.actor(), cid, &ids)
            .await
            .gql()?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Replaces the cover image (multipart upload).
    async fn set_work_cover(
        &self,
        ctx: &Context<'_>,
        work_id: ID,
        file: Upload,
    ) -> GqlResult<WorkNode> {
        let wid = parse_id(&work_id, "workId")?;
        let mut files = read_uploads(ctx, vec![file])?;
        let file = files
            .pop()
            .ok_or_else(|| invalid("file", "missing upload"))?;
        Ok(WorkNode(
            ctx.app()
                .set_work_cover(ctx.actor(), wid, file)
                .await
                .gql()?,
        ))
    }

    async fn remove_work_cover(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<WorkNode> {
        Ok(WorkNode(
            ctx.app()
                .remove_work_cover(ctx.actor(), parse_id(&work_id, "workId")?)
                .await
                .gql()?,
        ))
    }
}
