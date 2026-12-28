//! Reading content: volumes, chapters, pages and media (covers/pages).

use std::collections::HashMap;

use chrono::Utc;
use domain::{
    content::{Chapter, ChapterStatus, Media, MediaKind, MediaVariant, Volume},
    notification::NotificationKind,
    validation::{validate_language, validate_len},
    Permission, Timestamp,
};
use infrastructure::{
    crypto,
    db::PgConnection,
    images,
    repos::{
        self,
        content::{ChapterFields, ChapterVisibility, NewMedia, PageWithMedia},
    },
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest},
    Actor, App, AppError, AppResult,
};

pub const MAX_PAGES_PER_UPLOAD: usize = 200;
pub const MAX_PAGES_PER_CHAPTER: usize = 1000;

/// One image is converted at a time: each may take hundreds of megabytes.
static CONVERTING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

/// An uploaded file as received from the client. Only the bytes are trusted
/// after inspection; the file name is kept as metadata.
pub struct UploadFile {
    pub filename: Option<String>,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct ChapterInput {
    pub volume_id: Option<Option<Uuid>>,
    pub number: Option<f64>,
    pub title: Option<String>,
    pub language: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct ChapterCursor(i32, Uuid);

/// A page with its signed URL.
#[derive(Debug, Clone)]
pub struct PageView {
    pub id: Uuid,
    pub number: i32,
    pub media: Media,
    pub url: String,
    pub variants: Vec<SignedVariant>,
}

/// A resized copy of an image with its temporary URL.
#[derive(Debug, Clone)]
pub struct SignedVariant {
    pub width: i32,
    pub height: i32,
    pub url: String,
}

pub(crate) struct Prepared {
    pub(crate) media_id: Uuid,
    pub(crate) key: String,
    pub(crate) info: images::ImageInfo,
    size: i64,
    checksum: String,
    filename: Option<String>,
}

fn clean_filename(name: Option<String>) -> Option<String> {
    name.map(|n| {
        n.rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .chars()
            .take(200)
            .collect::<String>()
    })
    .filter(|n| !n.is_empty())
}

/// Outcome of one run of [`App::publish_due_chapters`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScheduledRun {
    pub published: u64,
    pub failed: u64,
}

/// Locks a chapter that is about to change and checks again, now that nobody
/// else can change it, whether the actor may: the team of the site always,
/// a group only its own drafts.
pub(crate) async fn lock_for_change(
    conn: &mut PgConnection,
    actor: &Actor,
    id: Uuid,
) -> AppResult<Chapter> {
    let ch = repos::content::lock_chapter(conn, id).await?;
    if actor.has(Permission::ChaptersManage) {
        return ch.ok_or(AppError::NotFound("chapter"));
    }
    let reach = repos::groups::reach(&mut *conn, &actor.group_ids(), id).await?;
    let (Some(ch), Some(reach)) = (ch, reach) else {
        return Err(AppError::Forbidden);
    };
    if reach.taken_down {
        return Err(AppError::Conflict(
            "chapter is off the air for copyright".into(),
        ));
    }
    if reach.waiting {
        return Err(AppError::Conflict(
            "chapter is under review; take it back first".into(),
        ));
    }
    if ch.publication_status == ChapterStatus::Draft && ch.scheduled_at.is_none() {
        return Ok(ch);
    }
    if !reach.trusted {
        return Err(AppError::Conflict(
            "the group can only change drafts".into(),
        ));
    }
    Ok(ch)
}

/// Takes a chapter off the air, or off the schedule: who publishes in the
/// site, and a trusted group for its own free ones.
async fn lock_for_withdrawing(
    conn: &mut PgConnection,
    actor: &Actor,
    id: Uuid,
) -> AppResult<Chapter> {
    if actor.has(Permission::WorksPublish) || actor.groups.is_empty() {
        actor.require(Permission::WorksPublish)?;
        return lock_for_publishing(conn, actor, id).await;
    }
    let ch = lock_for_change(conn, actor, id).await?;
    not_deleted(&ch)?;
    let trusted = repos::groups::reach(&mut *conn, &actor.group_ids(), id)
        .await?
        .is_some_and(|r| r.trusted);
    if !trusted {
        return Err(AppError::Forbidden);
    }
    not_paid(&ch)?;
    Ok(ch)
}

/// People paid to read it: only the team of the site takes it off the air.
fn not_paid(ch: &Chapter) -> AppResult<()> {
    if ch.is_paid() {
        return Err(AppError::Conflict("chapter is paid".into()));
    }
    Ok(())
}

pub(crate) fn not_deleted(ch: &Chapter) -> AppResult<()> {
    if ch.deleted_at.is_some() {
        return Err(AppError::Conflict(
            "chapter is deleted; restore it first".into(),
        ));
    }
    Ok(())
}

/// Loads and locks a chapter whose publication is about to change.
async fn lock_for_publishing(
    conn: &mut PgConnection,
    actor: &Actor,
    id: Uuid,
) -> AppResult<Chapter> {
    actor.require(Permission::ChaptersManage)?;
    let ch = repos::content::lock_chapter(conn, id)
        .await?
        .ok_or(AppError::NotFound("chapter"))?;
    not_deleted(&ch)?;
    Ok(ch)
}

fn check_space(group: &Option<domain::group::ScanGroup>, bytes: i64) -> AppResult<()> {
    match group {
        Some(g) if bytes <= g.max_bytes => Ok(()),
        _ => Err(AppError::Conflict(
            "the group has no space left for these files".into(),
        )),
    }
}

fn check_expected_count(expected: Option<i32>, actual: i32) -> AppResult<()> {
    match expected {
        Some(n) if n != actual => Err(AppError::Conflict(format!(
            "the chapter has {actual} pages, not {n}"
        ))),
        _ => Ok(()),
    }
}

pub(crate) fn require_pages(ch: &Chapter) -> AppResult<()> {
    if ch.page_count == 0 {
        return Err(AppError::Conflict(
            "a chapter needs pages before being published".into(),
        ));
    }
    Ok(())
}

/// Publishing or scheduling what a group sent is approving it.
async fn approve_waiting(conn: &mut PgConnection, actor: &Actor, id: Uuid) -> AppResult<()> {
    if let Some(r) = repos::groups::decide(&mut *conn, id, true, "", actor.user_id).await? {
        crate::groups::tell_group(conn, &r, NotificationKind::GroupApproved, "").await?;
    }
    Ok(())
}

/// Leaves a draft waiting for its time.
pub(crate) async fn schedule_locked(
    conn: &mut PgConnection,
    actor: &Actor,
    before: &Chapter,
    at: Timestamp,
) -> AppResult<Chapter> {
    if before.publication_status == ChapterStatus::Published {
        return Err(AppError::Conflict("chapter is already published".into()));
    }
    require_pages(before)?;
    approve_waiting(conn, actor, before.id).await?;
    let ch = repos::content::set_chapter_schedule(&mut *conn, before.id, Some(at), actor.user_id)
        .await?;
    audit::record(
        &mut *conn,
        actor,
        "chapter.scheduled",
        "chapter",
        Some(ch.id),
        json!({ "scheduledAt": { "before": before.scheduled_at, "after": ch.scheduled_at } }),
    )
    .await?;
    Ok(ch)
}

/// The single path that makes a chapter public, by hand or on schedule.
/// `before` must be locked by the caller's transaction.
pub(crate) async fn publish_locked(
    conn: &mut PgConnection,
    actor: &Actor,
    before: &Chapter,
) -> AppResult<Chapter> {
    approve_waiting(conn, actor, before.id).await?;
    let ch = repos::content::set_chapter_status(
        &mut *conn,
        before.id,
        ChapterStatus::Published,
        actor.user_id,
    )
    .await?;
    repos::content::refresh_work_last_chapter(&mut *conn, ch.work_id).await?;
    // only the first publication: fixing and republishing is not news
    let mut hold = None;
    if before.published_at.is_none() {
        hold = repos::billing::hold_chapter(&mut *conn, ch.id).await?;
        repos::notifications::notify_followers(&mut *conn, ch.work_id, ch.id).await?;
    }
    let ch = Chapter {
        free_at: hold.unwrap_or(ch.free_at),
        held: hold.map_or(ch.held, |until| until.is_none()),
        ..ch
    };
    let mut changes = json!({ "workId": ch.work_id });
    if let Some(until) = hold {
        changes["paid"] = json!(true);
        changes["freeAt"] = json!(until);
    }
    // no user behind it: the periodic job
    if actor.user_id.is_none() {
        changes["scheduledAt"] = json!(before.scheduled_at);
    }
    audit::record(
        &mut *conn,
        actor,
        "chapter.published",
        "chapter",
        Some(ch.id),
        changes,
    )
    .await?;
    Ok(ch)
}

impl App {
    // ----- visibility --------------------------------------------------------

    fn chapter_visibility(
        &self,
        actor: &Actor,
        work_id: Uuid,
        include_hidden: bool,
    ) -> AppResult<ChapterVisibility> {
        if include_hidden {
            if !actor.has(Permission::ChaptersManage) && actor.translates(work_id) {
                return Ok(ChapterVisibility {
                    groups: actor.group_ids(),
                    ..Default::default()
                });
            }
            actor.require(Permission::ChaptersManage)?;
            return Ok(ChapterVisibility {
                include_unpublished: true,
                include_deleted: true,
                ..Default::default()
            });
        }
        Ok(ChapterVisibility::default())
    }

    /// The group through which the actor takes care of a chapter: it is
    /// credited for it and translates the work.
    pub(crate) async fn group_reach(&self, actor: &Actor, id: Uuid) -> AppResult<Option<Uuid>> {
        if actor.groups.is_empty() {
            return Ok(None);
        }
        let found = repos::groups::reach(&self.db, &actor.group_ids(), id).await?;
        Ok(found.map(|r| r.group_id))
    }

    /// Whether `chapter` (and its work) can be read by the actor.
    async fn chapter_readable(&self, actor: &Actor, chapter: &Chapter) -> AppResult<bool> {
        if actor.has(Permission::ChaptersManage) {
            return Ok(true);
        }
        if chapter.deleted_at.is_some() || chapter.publication_status != ChapterStatus::Published {
            return Ok(self.group_reach(actor, chapter.id).await?.is_some());
        }
        let work = repos::works::find_by_id(&self.db, chapter.work_id).await?;
        Ok(work.is_some_and(|w| w.is_publicly_visible())
            || self.group_reach(actor, chapter.id).await?.is_some())
    }

    async fn work_for_management(
        &self,
        actor: &Actor,
        work_id: Uuid,
    ) -> AppResult<domain::catalog::Work> {
        actor.require(Permission::ChaptersManage)?;
        self.live_work(work_id).await
    }

    async fn live_work(&self, work_id: Uuid) -> AppResult<domain::catalog::Work> {
        let work = repos::works::find_by_id(&self.db, work_id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        if work.deleted_at.is_some() {
            return Err(AppError::Conflict(
                "work is deleted; restore it first".into(),
            ));
        }
        Ok(work)
    }

    /// For the team of the site and the group of the chapter. Whoever changes
    /// it checks again with `lock_for_change`.
    async fn chapter_for_management(&self, actor: &Actor, id: Uuid) -> AppResult<Chapter> {
        if self.group_reach(actor, id).await?.is_none() {
            actor.require(Permission::ChaptersManage)?;
        }
        repos::content::find_chapter(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("chapter"))
    }

    // ----- media URLs ----------------------------------------------------------

    /// Temporary, signed URL of a stored object.
    pub fn media_url(&self, media: &Media) -> String {
        self.storage
            .presign_get(&media.storage_key, self.settings.media_url_ttl)
    }

    /// Temporary URLs of the resized copies of an image, narrowest first.
    pub fn variant_urls(&self, media: &Media) -> Vec<SignedVariant> {
        media
            .variants
            .iter()
            .map(|v| SignedVariant {
                width: v.width,
                height: v.height,
                url: self
                    .storage
                    .presign_get(&v.storage_key, self.settings.media_url_ttl),
            })
            .collect()
    }

    pub async fn media_by_ids(&self, ids: &[Uuid]) -> AppResult<Vec<Media>> {
        Ok(repos::content::find_media_many(&self.db, ids).await?)
    }

    // ----- volumes -------------------------------------------------------------

    pub async fn list_volumes(
        &self,
        actor: &Actor,
        work_id: Uuid,
        include_deleted: bool,
    ) -> AppResult<Vec<Volume>> {
        let mut include_deleted = include_deleted;
        if include_deleted && !actor.has(Permission::ChaptersManage) && actor.translates(work_id) {
            include_deleted = false;
        }
        if include_deleted {
            actor.require(Permission::ChaptersManage)?;
        }
        Ok(repos::content::volumes_of(&self.db, work_id, include_deleted).await?)
    }

    pub async fn save_volume(
        &self,
        actor: &Actor,
        work_id: Option<Uuid>,
        id: Option<Uuid>,
        number: Option<i32>,
        title: Option<String>,
    ) -> AppResult<Volume> {
        actor.require(Permission::ChaptersManage)?;
        let before = match id {
            Some(id) => Some(
                repos::content::find_volume(&self.db, id)
                    .await?
                    .ok_or(AppError::NotFound("volume"))?,
            ),
            None => None,
        };
        let work_id = before
            .as_ref()
            .map(|v| v.work_id)
            .or(work_id)
            .ok_or(AppError::NotFound("work"))?;
        self.work_for_management(actor, work_id).await?;
        let number = number
            .or(before.as_ref().map(|v| v.number))
            .ok_or_else(|| AppError::validation("number", "required"))?;
        if !(0..=100_000).contains(&number) {
            return Err(AppError::validation(
                "number",
                "must be between 0 and 100000",
            ));
        }
        let title = title
            .or(before.as_ref().map(|v| v.title.clone()))
            .unwrap_or_default()
            .trim()
            .to_string();
        validate_len("title", &title, 0, 300)?;
        let vid = id.unwrap_or_else(domain::new_id);
        let mut tx = self.db.begin().await?;
        let vol = repos::content::upsert_volume(&mut *tx, vid, work_id, number, &title)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict(format!("volume {number} already exists"))
                } else {
                    e.into()
                }
            })?;
        let action = if before.is_some() {
            "volume.updated"
        } else {
            "volume.created"
        };
        audit::record(
            &mut *tx,
            actor,
            action,
            "volume",
            Some(vid),
            json!({ "workId": work_id, "number": number, "title": title }),
        )
        .await?;
        tx.commit().await?;
        Ok(vol)
    }

    pub async fn set_volume_deleted(
        &self,
        actor: &Actor,
        id: Uuid,
        deleted: bool,
    ) -> AppResult<Volume> {
        actor.require(Permission::ChaptersManage)?;
        repos::content::find_volume(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("volume"))?;
        let mut tx = self.db.begin().await?;
        let vol = repos::content::set_volume_deleted(&mut *tx, id, deleted).await?;
        let action = if deleted {
            "volume.deleted"
        } else {
            "volume.restored"
        };
        audit::record(
            &mut *tx,
            actor,
            action,
            "volume",
            Some(id),
            json!({ "number": vol.number }),
        )
        .await?;
        tx.commit().await?;
        Ok(vol)
    }

    // ----- chapters ------------------------------------------------------------

    /// Chapters of a work in reading order. Hidden (draft/deleted) chapters
    /// require `chapters.manage`; people of a group see the ones of theirs.
    pub async fn list_chapters(
        &self,
        actor: &Actor,
        work_id: Uuid,
        include_hidden: bool,
        descending: bool,
        page: PageRequest,
    ) -> AppResult<Page<Chapter>> {
        let vis = self.chapter_visibility(actor, work_id, include_hidden)?;
        let size = page.size()?;
        let after = page.cursor::<ChapterCursor>()?.map(|c| (c.0, c.1));
        let rows =
            repos::content::chapters_of(&self.db, work_id, &vis, descending, after, size + 1)
                .await?;
        let total = repos::content::count_chapters(&self.db, work_id, &vis).await?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |c| encode_cursor(&ChapterCursor(c.position, c.id)),
            |c| c,
        ))
    }

    pub async fn get_chapter(&self, actor: &Actor, id: Uuid) -> AppResult<Option<Chapter>> {
        let Some(chapter) = repos::content::find_chapter(&self.db, id).await? else {
            return Ok(None);
        };
        Ok(self
            .chapter_readable(actor, &chapter)
            .await?
            .then_some(chapter))
    }

    pub async fn chapters_by_ids(&self, ids: &[Uuid]) -> AppResult<Vec<Chapter>> {
        Ok(repos::content::find_chapters(&self.db, ids).await?)
    }

    /// Previous/next chapter in reading order, as visible to the actor.
    pub async fn adjacent_chapter(
        &self,
        actor: &Actor,
        chapter: &Chapter,
        next: bool,
    ) -> AppResult<Option<Chapter>> {
        let vis = if actor.has(Permission::ChaptersManage) {
            ChapterVisibility {
                include_unpublished: true,
                ..Default::default()
            }
        } else {
            ChapterVisibility::default()
        };
        Ok(repos::content::neighbour(&self.db, chapter, &vis, next).await?)
    }

    pub async fn public_chapter_counts(&self, work_ids: &[Uuid]) -> AppResult<HashMap<Uuid, i64>> {
        Ok(repos::content::public_chapter_counts(&self.db, work_ids).await?)
    }

    pub async fn latest_public_chapters(
        &self,
        work_ids: &[Uuid],
    ) -> AppResult<HashMap<Uuid, Chapter>> {
        let list = repos::content::latest_public_chapters(&self.db, work_ids).await?;
        Ok(list.into_iter().map(|c| (c.work_id, c)).collect())
    }

    /// What went off the air for copyright isn't sent again with the same number.
    async fn not_taken_down(&self, work: Uuid, number: f64, except: Uuid) -> AppResult<()> {
        if repos::groups::number_taken_down(&self.db, work, number, except).await? {
            return Err(AppError::Conflict("taken down for copyright".into()));
        }
        Ok(())
    }

    async fn validate_chapter_fields(&self, work_id: Uuid, f: &ChapterFields<'_>) -> AppResult<()> {
        let mut errs = domain::error::Validator::new();
        errs.check(
            f.number.is_finite() && (0.0..=100_000.0).contains(&f.number),
            "number",
            "must be between 0 and 100000",
        );
        errs.add(validate_len("title", f.title, 0, 300));
        errs.add(validate_language("language", f.language));
        errs.finish()?;
        if let Some(vid) = f.volume_id {
            let vol = repos::content::find_volume(&self.db, vid).await?;
            if !vol.is_some_and(|v| v.work_id == work_id && v.deleted_at.is_none()) {
                return Err(AppError::validation(
                    "volumeId",
                    "volume does not belong to this work",
                ));
            }
        }
        Ok(())
    }

    /// With `group`, it is credited to it, and the people of the group take
    /// care of it.
    pub async fn create_chapter(
        &self,
        actor: &Actor,
        work_id: Uuid,
        group: Option<Uuid>,
        input: ChapterInput,
    ) -> AppResult<Chapter> {
        let in_group = group.is_some_and(|g| actor.works_in(g));
        if !in_group {
            actor.require(Permission::ChaptersManage)?;
            if group.is_some() {
                actor.require(Permission::GroupsManage)?;
            }
        }
        if let Some(g) = group {
            if !repos::groups::may_translate(&self.db, g, work_id).await? {
                return Err(AppError::Forbidden);
            }
        }
        self.live_work(work_id).await?;
        let title = input.title.unwrap_or_default().trim().to_string();
        let language = input
            .language
            .unwrap_or_else(|| "pt-BR".into())
            .trim()
            .to_string();
        let number = input
            .number
            .ok_or_else(|| AppError::validation("number", "required"))?;
        let fields = ChapterFields {
            volume_id: input.volume_id.flatten(),
            number,
            title: &title,
            language: &language,
        };
        self.validate_chapter_fields(work_id, &fields).await?;
        let id = domain::new_id();
        if in_group {
            self.not_taken_down(work_id, number, id).await?;
        }
        let mut tx = self.db.begin().await?;
        if let (Some(g), true) = (group, in_group) {
            // one at a time: the count below is right
            let found = repos::groups::lock(&mut tx, g)
                .await?
                .ok_or(AppError::Forbidden)?;
            let (_, today) = repos::groups::usage(&mut *tx, g).await?;
            if today >= i64::from(found.max_chapters_day) {
                return Err(AppError::Conflict(
                    "the group reached its chapters of the day".into(),
                ));
            }
        }
        let mut ch = repos::content::insert_chapter(&mut tx, id, work_id, &fields, actor.user_id)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict(format!("chapter {number} ({language}) already exists"))
                } else {
                    e.into()
                }
            })?;
        let mut changes = json!({ "workId": work_id, "number": number, "title": title });
        if let Some(g) = group {
            repos::groups::credit(&mut tx, &[id], &[g]).await?;
            ch = repos::content::place_by_number(&mut tx, ch).await?;
            changes["groupId"] = json!(g);
        }
        audit::record(
            &mut *tx,
            actor,
            "chapter.created",
            "chapter",
            Some(id),
            changes,
        )
        .await?;
        tx.commit().await?;
        Ok(ch)
    }

    pub async fn update_chapter(
        &self,
        actor: &Actor,
        id: Uuid,
        input: ChapterInput,
    ) -> AppResult<Chapter> {
        let before = self.chapter_for_management(actor, id).await?;
        not_deleted(&before)?;
        let title = input
            .title
            .unwrap_or_else(|| before.title.clone())
            .trim()
            .to_string();
        let language = input
            .language
            .unwrap_or_else(|| before.language.clone())
            .trim()
            .to_string();
        let fields = ChapterFields {
            volume_id: input.volume_id.unwrap_or(before.volume_id),
            number: input.number.unwrap_or(before.number),
            title: &title,
            language: &language,
        };
        self.validate_chapter_fields(before.work_id, &fields)
            .await?;
        if !actor.has(Permission::ChaptersManage) && fields.number != before.number {
            self.not_taken_down(before.work_id, fields.number, id)
                .await?;
        }
        let mut tx = self.db.begin().await?;
        let before = lock_for_change(&mut tx, actor, id).await?;
        not_deleted(&before)?;
        let ch = repos::content::update_chapter(&mut *tx, id, &fields, actor.user_id)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict(format!(
                        "chapter {} ({language}) already exists",
                        fields.number
                    ))
                } else {
                    e.into()
                }
            })?;
        let changes = domain::audit::diff(
            &json!({ "number": before.number, "title": before.title, "language": before.language, "volumeId": before.volume_id }),
            &json!({ "number": ch.number, "title": ch.title, "language": ch.language, "volumeId": ch.volume_id }),
        );
        audit::record(
            &mut *tx,
            actor,
            "chapter.updated",
            "chapter",
            Some(id),
            changes,
        )
        .await?;
        tx.commit().await?;
        Ok(ch)
    }

    /// Publishes or unpublishes now; either way a pending schedule is cancelled.
    pub async fn set_chapter_status(
        &self,
        actor: &Actor,
        id: Uuid,
        status: ChapterStatus,
    ) -> AppResult<Chapter> {
        let mut tx = self.db.begin().await?;
        let before = if status == ChapterStatus::Published {
            actor.require(Permission::WorksPublish)?;
            lock_for_publishing(&mut tx, actor, id).await?
        } else {
            lock_for_withdrawing(&mut tx, actor, id).await?
        };
        let ch = if status == ChapterStatus::Published {
            require_pages(&before)?;
            publish_locked(&mut tx, actor, &before).await?
        } else {
            let ch =
                repos::content::set_chapter_status(&mut *tx, id, status, actor.user_id).await?;
            repos::content::refresh_work_last_chapter(&mut *tx, ch.work_id).await?;
            audit::record(
                &mut *tx,
                actor,
                "chapter.unpublished",
                "chapter",
                Some(id),
                json!({ "workId": ch.work_id }),
            )
            .await?;
            ch
        };
        tx.commit().await?;
        Ok(ch)
    }

    /// Schedules (or reschedules) the publication of a draft. Same rules as
    /// publishing it now, checked again when the time comes.
    pub async fn schedule_chapter(
        &self,
        actor: &Actor,
        id: Uuid,
        at: Timestamp,
    ) -> AppResult<Chapter> {
        actor.require(Permission::WorksPublish)?;
        if at <= Utc::now() {
            return Err(AppError::validation("at", "must be in the future"));
        }
        let mut tx = self.db.begin().await?;
        let before = lock_for_publishing(&mut tx, actor, id).await?;
        let ch = schedule_locked(&mut tx, actor, &before, at).await?;
        tx.commit().await?;
        Ok(ch)
    }

    /// Cancels a schedule; the chapter stays a draft.
    pub async fn unschedule_chapter(&self, actor: &Actor, id: Uuid) -> AppResult<Chapter> {
        let mut tx = self.db.begin().await?;
        let before = lock_for_withdrawing(&mut tx, actor, id).await?;
        if before.scheduled_at.is_none() {
            return Ok(before);
        }
        let ch = repos::content::set_chapter_schedule(&mut *tx, id, None, actor.user_id).await?;
        audit::record(
            &mut *tx,
            actor,
            "chapter.unscheduled",
            "chapter",
            Some(id),
            json!({ "scheduledAt": { "before": before.scheduled_at, "after": null } }),
        )
        .await?;
        tx.commit().await?;
        Ok(ch)
    }

    /// Publishes every chapter whose scheduled time has come, each in its own
    /// transaction so one failure does not hold back the others. Safe to run
    /// in several instances at once. Fails only if the due list cannot be read.
    pub async fn publish_due_chapters(&self) -> AppResult<ScheduledRun> {
        let mut run = ScheduledRun::default();
        for id in repos::content::due_chapter_ids(&self.db).await? {
            match self.publish_due_chapter(id).await {
                Ok(Some(true)) => run.published += 1,
                Ok(Some(false)) => run.failed += 1,
                Ok(None) => {}
                Err(e) => {
                    // stays scheduled: tried again on the next run
                    tracing::error!(chapter_id = %id, error = %e, "scheduled publication failed");
                    run.failed += 1;
                }
            }
        }
        Ok(run)
    }

    /// `Some(true)` published, `Some(false)` schedule dropped because the
    /// chapter cannot be published, `None` nothing left to do.
    async fn publish_due_chapter(&self, id: Uuid) -> AppResult<Option<bool>> {
        let system = Actor::default();
        let mut tx = self.db.begin().await?;
        let Some(ch) = repos::content::lock_due_chapter(&mut tx, id).await? else {
            return Ok(None);
        };
        let publishable = ch.page_count > 0;
        if publishable {
            publish_locked(&mut tx, &system, &ch).await?;
        } else {
            repos::content::set_chapter_schedule(&mut *tx, id, None, None).await?;
            audit::record(
                &mut *tx,
                &system,
                "chapter.schedule_failed",
                "chapter",
                Some(id),
                json!({ "scheduledAt": ch.scheduled_at, "reason": "no pages" }),
            )
            .await?;
        }
        tx.commit().await?;
        if publishable {
            tracing::info!(chapter_id = %id, "scheduled chapter published");
        } else {
            tracing::error!(chapter_id = %id, "schedule dropped: the chapter has no pages");
        }
        Ok(Some(publishable))
    }

    pub async fn set_chapter_deleted(
        &self,
        actor: &Actor,
        id: Uuid,
        deleted: bool,
    ) -> AppResult<Chapter> {
        let before = self.chapter_for_management(actor, id).await?;
        if before.deleted_at.is_some() == deleted {
            return Ok(before);
        }
        let mut tx = self.db.begin().await?;
        let locked = lock_for_change(&mut tx, actor, id).await?;
        if !actor.has(Permission::ChaptersManage) {
            not_paid(&locked)?;
        }
        let ch = repos::content::set_chapter_deleted(&mut *tx, id, deleted, actor.user_id)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict("another chapter now uses this number".into())
                } else {
                    e.into()
                }
            })?;
        repos::content::refresh_work_last_chapter(&mut *tx, ch.work_id).await?;
        let coins_returned = match deleted {
            true => repos::coins::return_unlocks(&mut *tx, &[id], false, "").await?,
            false => 0,
        };
        let action = if deleted {
            "chapter.deleted"
        } else {
            "chapter.restored"
        };
        audit::record(
            &mut *tx,
            actor,
            action,
            "chapter",
            Some(id),
            json!({ "workId": ch.work_id, "number": ch.number, "coinsReturnedTo": coins_returned }),
        )
        .await?;
        tx.commit().await?;
        Ok(ch)
    }

    /// Sets the reading order. `ordered_ids` must list every live chapter.
    pub async fn reorder_chapters(
        &self,
        actor: &Actor,
        work_id: Uuid,
        ordered_ids: &[Uuid],
    ) -> AppResult<Vec<Chapter>> {
        self.work_for_management(actor, work_id).await?;
        let mut live = repos::content::live_chapter_ids(&self.db, work_id).await?;
        let mut given = ordered_ids.to_vec();
        live.sort();
        given.sort();
        given.dedup();
        if live != given || given.len() != ordered_ids.len() {
            return Err(AppError::validation(
                "chapterIds",
                "must list every chapter of the work exactly once",
            ));
        }
        let mut tx = self.db.begin().await?;
        repos::content::reorder_chapters(&mut tx, work_id, ordered_ids).await?;
        audit::record(
            &mut *tx,
            actor,
            "chapter.reordered",
            "work",
            Some(work_id),
            json!({ "order": ordered_ids }),
        )
        .await?;
        tx.commit().await?;
        let vis = ChapterVisibility {
            include_unpublished: true,
            ..Default::default()
        };
        Ok(repos::content::chapters_of(&self.db, work_id, &vis, false, None, 10_000).await?)
    }

    // ----- pages -----------------------------------------------------------------

    /// None while it is only for subscribers (see `chapter_locked`).
    pub async fn chapter_pages(
        &self,
        actor: &Actor,
        chapter: &Chapter,
    ) -> AppResult<Vec<PageView>> {
        // Visibility check and page load are independent reads: run them
        // together and discard the pages (no URLs signed) if not readable.
        let (readable, locked, rows) = tokio::try_join!(
            self.chapter_readable(actor, chapter),
            self.chapter_locked(actor, chapter),
            async { Ok(repos::content::pages_of(&self.db, chapter.id).await?) },
        )?;
        if !readable {
            return Err(AppError::NotFound("chapter"));
        }
        if locked {
            return Ok(Vec::new());
        }
        Ok(rows.into_iter().map(|p| self.page_view(p)).collect())
    }

    fn page_view(&self, p: PageWithMedia) -> PageView {
        let url = self.media_url(&p.media);
        let variants = self.variant_urls(&p.media);
        PageView {
            id: p.page_id,
            number: p.page_number,
            media: p.media,
            url,
            variants,
        }
    }

    /// Validates every file before storing any of them (all-or-nothing), and
    /// converts them to WebP. A single image is always converted; the others
    /// only while there is time, so that the answer comes before the proxy
    /// gives up.
    pub(crate) async fn prepare_uploads(
        &self,
        files: Vec<UploadFile>,
        key_prefix: &str,
    ) -> AppResult<Vec<(Prepared, Vec<u8>)>> {
        let mut errors = Vec::new();
        let mut inspected = Vec::new();
        let refused = |i: usize, e: images::ImageError| domain::FieldError {
            field: format!("files.{i}"),
            message: e.to_string(),
        };
        for (i, f) in files.into_iter().enumerate() {
            match images::inspect(&f.bytes, self.settings.media_max_file_bytes) {
                Ok(info) => inspected.push((i, f, info)),
                Err(e) => errors.push(refused(i, e)),
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        let deadline = tokio::time::Instant::now() + self.settings.upload_convert_time;
        let mut out = Vec::new();
        for (i, f, info) in inspected {
            // goes along with the work, which goes on if the request is dropped
            let turn = CONVERTING.acquire().await.map_err(AppError::internal)?;
            if i > 0 && tokio::time::Instant::now() >= deadline {
                return Err(AppError::UploadTooSlow);
            }
            let converted = tokio::task::spawn_blocking(move || {
                let _turn = turn;
                images::to_webp(info, f.bytes)
            })
            .await
            .map_err(AppError::internal)?;
            match converted {
                Ok((info, bytes)) => {
                    let media_id = domain::new_id();
                    let key = format!("{key_prefix}/{media_id}.{}", info.extension);
                    let prepared = Prepared {
                        media_id,
                        key,
                        size: bytes.len() as i64,
                        checksum: crypto::sha256_hex(&bytes),
                        filename: clean_filename(f.filename),
                        info,
                    };
                    out.push((prepared, bytes));
                }
                Err(e) => errors.push(refused(i, e)),
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        Ok(out)
    }

    pub(crate) async fn store_all(&self, prepared: &mut [(Prepared, Vec<u8>)]) -> AppResult<()> {
        let mut stored: Vec<String> = Vec::new();
        for (p, bytes) in prepared.iter_mut() {
            if let Err(e) = self
                .storage
                .put(&p.key, std::mem::take(bytes), p.info.content_type)
                .await
            {
                self.delete_objects(&stored).await;
                return Err(AppError::internal(e));
            }
            stored.push(p.key.clone());
        }
        Ok(())
    }

    pub(crate) async fn delete_objects(&self, keys: &[String]) {
        for k in keys {
            if let Err(e) = self.storage.delete(k).await {
                tracing::warn!(error = %e, key = %k, "failed to delete stored object");
            }
        }
    }

    pub(crate) fn new_media<'a>(
        &self,
        actor: &Actor,
        kind: MediaKind,
        p: &'a Prepared,
    ) -> NewMedia<'a> {
        NewMedia {
            id: p.media_id,
            kind,
            storage_key: &p.key,
            content_type: p.info.content_type,
            byte_size: p.size,
            width: p.info.width as i32,
            height: p.info.height as i32,
            checksum_sha256: &p.checksum,
            original_filename: p.filename.as_deref(),
            created_by: actor.user_id,
            group_id: None,
        }
    }

    /// Appends pages to a chapter, in the given order.
    ///
    /// With `expected_count`, only if the chapter has exactly that many pages: a client that lost the response can send the same
    /// files again without duplicating them.
    pub async fn upload_pages(
        &self,
        actor: &Actor,
        chapter_id: Uuid,
        files: Vec<UploadFile>,
        expected_count: Option<i32>,
    ) -> AppResult<Vec<PageView>> {
        let group = self.group_reach(actor, chapter_id).await?;
        if group.is_none() {
            actor.require(Permission::MediaUpload)?;
        }
        // the team of the site doesn't use the space of a group
        let group = group.filter(|_| !actor.has(Permission::ChaptersManage));
        let chapter = self.chapter_for_management(actor, chapter_id).await?;
        not_deleted(&chapter)?;
        if files.is_empty() || files.len() > MAX_PAGES_PER_UPLOAD {
            return Err(AppError::validation(
                "files",
                &format!("send 1 to {MAX_PAGES_PER_UPLOAD} files"),
            ));
        }
        // cheap early check; repeated below with the chapter locked
        check_expected_count(expected_count, chapter.page_count)?;
        if chapter.page_count as usize + files.len() > MAX_PAGES_PER_CHAPTER {
            return Err(AppError::validation(
                "files",
                &format!("a chapter holds at most {MAX_PAGES_PER_CHAPTER} pages"),
            ));
        }
        if let Some(g) = group {
            // cheap early check, for a group already full; what the files take is
            // known once converted, and checked below with the group locked
            let found = repos::groups::find(&self.db, g).await?;
            check_space(&found, repos::groups::usage(&self.db, g).await?.0 + 1)?;
        }
        let mut prepared = self
            .prepare_uploads(
                files,
                &format!("works/{}/chapters/{}", chapter.work_id, chapter.id),
            )
            .await?;
        let bytes: i64 = prepared.iter().map(|(p, _)| p.size).sum();
        self.store_all(&mut prepared).await?;
        let keys: Vec<String> = prepared.iter().map(|(p, _)| p.key.clone()).collect();

        let result: AppResult<()> = async {
            let mut tx = self.db.begin().await?;
            not_deleted(&lock_for_change(&mut tx, actor, chapter_id).await?)?;
            let start: i32 = repos::content::page_ids_of(&mut *tx, chapter_id)
                .await?
                .len() as i32;
            check_expected_count(expected_count, start)?;
            if let Some(g) = group {
                let found = repos::groups::lock(&mut tx, g).await?;
                check_space(&found, repos::groups::usage(&mut *tx, g).await?.0 + bytes)?;
            }
            for (i, (p, _)) in prepared.iter().enumerate() {
                let media = NewMedia {
                    group_id: group,
                    ..self.new_media(actor, MediaKind::Page, p)
                };
                repos::content::insert_media(&mut *tx, &media).await?;
                repos::content::insert_page(&mut *tx, chapter_id, p.media_id, start + i as i32 + 1)
                    .await?;
            }
            repos::content::sync_page_count(&mut tx, chapter_id).await?;
            audit::record(
                &mut *tx,
                actor,
                "chapter.pages_added",
                "chapter",
                Some(chapter_id),
                json!({ "count": prepared.len() }),
            )
            .await?;
            tx.commit().await?;
            Ok(())
        }
        .await;
        if let Err(e) = result {
            self.delete_objects(&keys).await;
            return Err(e);
        }
        let rows = repos::content::pages_of(&self.db, chapter_id).await?;
        Ok(rows.into_iter().map(|p| self.page_view(p)).collect())
    }

    /// Sets the page order; `ordered_ids` must list every page of the chapter.
    pub async fn reorder_pages(
        &self,
        actor: &Actor,
        chapter_id: Uuid,
        ordered_ids: &[Uuid],
    ) -> AppResult<Vec<PageView>> {
        self.chapter_for_management(actor, chapter_id).await?;
        let mut tx = self.db.begin().await?;
        lock_for_change(&mut tx, actor, chapter_id).await?;
        let mut current = repos::content::page_ids_of(&mut *tx, chapter_id).await?;
        let mut given = ordered_ids.to_vec();
        current.sort();
        given.sort();
        given.dedup();
        if current != given || given.len() != ordered_ids.len() {
            return Err(AppError::validation(
                "pageIds",
                "must list every page of the chapter exactly once",
            ));
        }
        repos::content::renumber_pages(&mut tx, chapter_id, ordered_ids).await?;
        audit::record(
            &mut *tx,
            actor,
            "chapter.pages_reordered",
            "chapter",
            Some(chapter_id),
            json!({ "count": ordered_ids.len() }),
        )
        .await?;
        tx.commit().await?;
        let rows = repos::content::pages_of(&self.db, chapter_id).await?;
        Ok(rows.into_iter().map(|p| self.page_view(p)).collect())
    }

    /// Removes pages (bulk); their media is soft-deleted and remaining pages renumbered.
    pub async fn delete_pages(
        &self,
        actor: &Actor,
        chapter_id: Uuid,
        page_ids: &[Uuid],
    ) -> AppResult<Vec<PageView>> {
        self.chapter_for_management(actor, chapter_id).await?;
        if page_ids.is_empty() || page_ids.len() > MAX_PAGES_PER_CHAPTER {
            return Err(AppError::validation("pageIds", "provide at least one page"));
        }
        let mut tx = self.db.begin().await?;
        let chapter = lock_for_change(&mut tx, actor, chapter_id).await?;
        let media = repos::content::delete_pages(&mut tx, chapter_id, page_ids).await?;
        if media.len() != page_ids.len() {
            return Err(AppError::validation(
                "pageIds",
                "some pages do not belong to this chapter",
            ));
        }
        repos::works::soft_delete_media(&mut *tx, &media).await?;
        let remaining = repos::content::page_ids_of(&mut *tx, chapter_id).await?;
        if remaining.is_empty() && chapter.scheduled_at.is_some() {
            return Err(AppError::Conflict(
                "chapter is scheduled; cancel the schedule before removing its last page".into(),
            ));
        }
        repos::content::renumber_pages(&mut tx, chapter_id, &remaining).await?;
        audit::record(
            &mut *tx,
            actor,
            "chapter.pages_deleted",
            "chapter",
            Some(chapter_id),
            json!({ "pageIds": page_ids, "mediaIds": media }),
        )
        .await?;
        tx.commit().await?;
        let rows = repos::content::pages_of(&self.db, chapter_id).await?;
        Ok(rows.into_iter().map(|p| self.page_view(p)).collect())
    }

    // ----- covers ----------------------------------------------------------------

    pub async fn set_work_cover(
        &self,
        actor: &Actor,
        work_id: Uuid,
        file: UploadFile,
    ) -> AppResult<domain::catalog::Work> {
        actor.require(Permission::MediaUpload)?;
        actor.require(Permission::WorksManage)?;
        let work = repos::works::find_by_id(&self.db, work_id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        let mut prepared = self
            .prepare_uploads(vec![file], &format!("works/{work_id}/cover"))
            .await?;
        let original = prepared[0].1.clone();
        self.store_all(&mut prepared).await?;
        let (p, _) = &prepared[0];
        let result: AppResult<()> = async {
            let mut tx = self.db.begin().await?;
            repos::content::insert_media(&mut *tx, &self.new_media(actor, MediaKind::Cover, p))
                .await?;
            repos::works::set_cover(&mut *tx, work_id, Some(p.media_id)).await?;
            if let Some(old) = work.cover_media_id {
                repos::works::soft_delete_media(&mut *tx, &[old]).await?;
            }
            audit::record(
                &mut *tx,
                actor,
                "work.cover_changed",
                "work",
                Some(work_id),
                json!({ "before": work.cover_media_id, "after": p.media_id }),
            )
            .await?;
            tx.commit().await?;
            Ok(())
        }
        .await;
        if let Err(e) = result {
            self.delete_objects(std::slice::from_ref(&p.key)).await;
            return Err(e);
        }
        self.make_copies(p.media_id, MediaKind::Cover, &p.key, original)
            .await;
        repos::works::find_by_id(&self.db, work_id)
            .await?
            .ok_or(AppError::NotFound("work"))
    }

    pub async fn remove_work_cover(
        &self,
        actor: &Actor,
        work_id: Uuid,
    ) -> AppResult<domain::catalog::Work> {
        actor.require(Permission::WorksManage)?;
        let work = repos::works::find_by_id(&self.db, work_id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        let Some(old) = work.cover_media_id else {
            return Ok(work);
        };
        let mut tx = self.db.begin().await?;
        repos::works::set_cover(&mut *tx, work_id, None).await?;
        repos::works::soft_delete_media(&mut *tx, &[old]).await?;
        audit::record(
            &mut *tx,
            actor,
            "work.cover_removed",
            "work",
            Some(work_id),
            json!({ "before": old }),
        )
        .await?;
        tx.commit().await?;
        repos::works::find_by_id(&self.db, work_id)
            .await?
            .ok_or(AppError::NotFound("work"))
    }

    /// Makes and stores the resized copies of a cover or a page. Best effort:
    /// on failure the image keeps only the original (logged).
    pub(crate) async fn make_copies(
        &self,
        media: Uuid,
        kind: MediaKind,
        key: &str,
        bytes: Vec<u8>,
    ) -> usize {
        let made = tokio::task::spawn_blocking(move || match kind {
            MediaKind::Page => images::page_copies(&bytes),
            _ => images::resized_copies(&bytes, &images::COVER_WIDTHS),
        })
        .await;
        let copies = match made {
            Ok(Ok(copies)) => copies,
            Ok(Err(e)) => {
                tracing::warn!(%media, error = %e, "could not make copies");
                return 0;
            }
            Err(e) => {
                tracing::warn!(%media, error = %e, "copy task failed");
                return 0;
            }
        };
        let (content_type, extension) = match kind {
            MediaKind::Page => ("image/webp", "webp"),
            _ => ("image/jpeg", "jpg"),
        };
        let stem = key.rsplit_once('.').map_or(key, |(stem, _)| stem);
        let mut variants = Vec::with_capacity(copies.len());
        for c in copies {
            let variant_key = format!("{stem}-w{}.{extension}", c.width);
            let byte_size = c.bytes.len() as i64;
            if let Err(e) = self.storage.put(&variant_key, c.bytes, content_type).await {
                tracing::warn!(%media, error = %e, "could not store a copy");
                // a page is tried again by `media-variants`, over the same keys
                if kind == MediaKind::Page {
                    return 0;
                }
                break;
            }
            variants.push(MediaVariant {
                width: c.width as i32,
                height: c.height as i32,
                storage_key: variant_key,
                content_type: content_type.into(),
                byte_size,
            });
        }
        if let Err(e) = repos::content::set_media_variants(&self.db, media, &variants).await {
            tracing::warn!(%media, error = %e, "could not record copies");
            let keys: Vec<String> = variants.iter().map(|v| v.storage_key.clone()).collect();
            self.delete_objects(&keys).await;
            return 0;
        }
        variants.len()
    }

    /// Reads a stored image and makes its copies.
    async fn copy_stored(&self, m: &Media) -> usize {
        match self.storage.get(&m.storage_key).await {
            Ok(bytes) => self.make_copies(m.id, m.kind, &m.storage_key, bytes).await,
            Err(e) => {
                tracing::warn!(media = %m.id, error = %e, "could not read an image");
                0
            }
        }
    }

    /// Makes the copies of one page just uploaded. False: none is waiting.
    pub async fn make_waiting_copies(&self) -> AppResult<bool> {
        let Some(m) = repos::content::take_waiting_page(&self.db).await? else {
            return Ok(false);
        };
        self.copy_stored(&m).await;
        Ok(true)
    }

    /// Makes the copies of pages uploaded before they existed. It can be
    /// stopped and run again: what is done stays done. Returns how many pages
    /// got lighter copies.
    pub async fn backfill_page_copies(&self) -> AppResult<usize> {
        let (mut after, mut seen, mut done) = (Uuid::nil(), 0, 0);
        loop {
            let batch = repos::content::pages_without_copies(&self.db, after, 100).await?;
            let Some(last) = batch.last() else {
                return Ok(done);
            };
            after = last.id;
            for m in &batch {
                done += usize::from(self.copy_stored(m).await > 0);
            }
            seen += batch.len();
            tracing::info!(pages = seen, lighter = done, "making page copies");
        }
    }

    /// Makes the resized copies of covers uploaded before they existed
    /// (`api media-variants`). Returns how many covers got copies.
    pub async fn backfill_cover_variants(&self) -> AppResult<usize> {
        let covers = repos::content::covers_without_variants(&self.db, 10_000).await?;
        let mut done = 0;
        for m in &covers {
            done += usize::from(self.copy_stored(m).await > 0);
        }
        Ok(done)
    }

    /// Deletes stored objects of media soft-deleted more than `days` ago.
    /// Returns how many objects were removed.
    pub async fn collect_media_garbage(&self, days: i32) -> AppResult<usize> {
        let mut removed = 0;
        loop {
            let batch = repos::content::garbage_media(&self.db, days, 200).await?;
            if batch.is_empty() {
                return Ok(removed);
            }
            for m in batch {
                for v in &m.variants {
                    self.storage
                        .delete(&v.storage_key)
                        .await
                        .map_err(AppError::internal)?;
                }
                self.storage
                    .delete(&m.storage_key)
                    .await
                    .map_err(AppError::internal)?;
                repos::content::delete_media_row(&self.db, m.id).await?;
                removed += 1;
            }
        }
    }
}
