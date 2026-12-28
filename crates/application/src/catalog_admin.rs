//! Catalog administration: works, creators and taxonomies. Every change is
//! authorized, validated, executed in a transaction and audited.

use domain::{
    audit::diff,
    catalog::{
        normalize_named, ContentRating, CreatorRole, PublicationStatus, ReadingDirection,
        TaxonomyKind, Term, Work, WorkDraft, WorkStatus, WorkType,
    },
    source::{is_external_id, WorkSource},
    validation::{clean_list, validate_len},
    Permission,
};
use infrastructure::repos::{self, creators::CreatorQuery};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest},
    Actor, App, AppError, AppResult,
};

pub const MAX_BULK_ITEMS: usize = 100;
const MAX_LINKS: usize = 30;

/// Fields for creating/updating a work. `None` keeps the current value;
/// `Some(None)` clears optional values.
#[derive(Debug, Clone, Default)]
pub struct WorkInput {
    pub slug: Option<String>,
    pub title: Option<String>,
    pub alt_titles: Option<Vec<String>>,
    pub synopsis: Option<String>,
    /// When omitted, writing another synopsis clears it.
    pub synopsis_untranslated: Option<bool>,
    pub share_title: Option<String>,
    pub share_description: Option<String>,
    pub show_schedule: Option<bool>,
    pub work_type: Option<WorkType>,
    pub status: Option<WorkStatus>,
    pub original_language: Option<String>,
    pub origin_country: Option<Option<String>>,
    pub release_year: Option<Option<i32>>,
    pub content_rating: Option<ContentRating>,
    pub reading_direction: Option<ReadingDirection>,
    pub metadata: Option<Value>,
    pub genre_ids: Option<Vec<Uuid>>,
    pub category_ids: Option<Vec<Uuid>>,
    pub tag_ids: Option<Vec<Uuid>>,
    pub author_ids: Option<Vec<Uuid>>,
    pub artist_ids: Option<Vec<Uuid>>,
    /// Where the data came from.
    pub source: Option<(WorkSource, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkWorkAction {
    Publish,
    Unpublish,
    Archive,
    Delete,
    Restore,
}

#[derive(Debug, Clone)]
pub struct BulkFailure {
    pub id: Uuid,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct BulkResult {
    pub succeeded: Vec<Uuid>,
    pub failed: Vec<BulkFailure>,
}

#[derive(Debug, Clone, Default)]
pub struct NamedInput {
    pub slug: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub alt_names: Option<Vec<String>>,
}

pub(crate) fn dedup(ids: &[Uuid]) -> Vec<Uuid> {
    let mut out = Vec::new();
    for id in ids {
        if !out.contains(id) {
            out.push(*id);
        }
    }
    out
}

/// Audit snapshot of a work without volatile fields.
fn snapshot(work: &Work, relations: Value) -> Value {
    let mut v = serde_json::to_value(work).unwrap_or_default();
    if let Some(obj) = v.as_object_mut() {
        for k in [
            "updated_at",
            "updated_by",
            "created_at",
            "created_by",
            "view_count",
            "last_chapter_at",
        ] {
            obj.remove(k);
        }
        if let Some(rel) = relations.as_object() {
            for (k, val) in rel {
                obj.insert(k.clone(), val.clone());
            }
        }
    }
    v
}

pub fn error_code(e: &AppError) -> &'static str {
    match e {
        AppError::Validation(_) => "BAD_USER_INPUT",
        AppError::Unauthenticated => "UNAUTHENTICATED",
        AppError::TwoFactorRequired => "TWO_FACTOR_REQUIRED",
        AppError::Forbidden => "FORBIDDEN",
        AppError::NotFound(_) => "NOT_FOUND",
        AppError::Conflict(_) => "CONFLICT",
        AppError::RateLimited { .. } => "RATE_LIMITED",
        AppError::UploadTooSlow => "UPLOAD_TOO_SLOW",
        AppError::Internal(_) => "INTERNAL_SERVER_ERROR",
    }
}

#[derive(Serialize, Deserialize)]
struct CreatorCursor(String, Uuid);

impl App {
    async fn ensure_terms_exist(
        &self,
        kind: TaxonomyKind,
        ids: &[Uuid],
        field: &str,
    ) -> AppResult<()> {
        if ids.len() > MAX_LINKS {
            return Err(AppError::validation(
                field,
                &format!("at most {MAX_LINKS} items"),
            ));
        }
        if !ids.is_empty()
            && repos::terms::count_live(&self.db, kind, ids).await? != ids.len() as i64
        {
            return Err(AppError::validation(field, "unknown or deleted id"));
        }
        Ok(())
    }

    async fn ensure_creators_exist(&self, ids: &[Uuid], field: &str) -> AppResult<()> {
        if ids.len() > MAX_LINKS {
            return Err(AppError::validation(
                field,
                &format!("at most {MAX_LINKS} items"),
            ));
        }
        if !ids.is_empty() && repos::creators::count_live(&self.db, ids).await? != ids.len() as i64
        {
            return Err(AppError::validation(field, "unknown or deleted id"));
        }
        Ok(())
    }

    /// Validates and writes a work plus its relations inside one transaction.
    async fn save_work(
        &self,
        actor: &Actor,
        id: Uuid,
        before: Option<&Work>,
        mut input: WorkInput,
    ) -> AppResult<Work> {
        let mut draft = match before {
            Some(w) => WorkDraft::from_work(w),
            None => WorkDraft {
                slug: String::new(),
                title: input
                    .title
                    .clone()
                    .ok_or_else(|| AppError::validation("title", "required"))?,
                alt_titles: vec![],
                synopsis: String::new(),
                synopsis_untranslated: false,
                share_title: String::new(),
                share_description: String::new(),
                show_schedule: false,
                work_type: input
                    .work_type
                    .ok_or_else(|| AppError::validation("type", "required"))?,
                status: WorkStatus::Ongoing,
                original_language: "ja".into(),
                origin_country: None,
                release_year: None,
                content_rating: ContentRating::Safe,
                reading_direction: ReadingDirection::Rtl,
                metadata: json!({}),
            },
        };
        if let Some(v) = input.title.take() {
            draft.title = v;
            if before.is_none() && input.slug.is_none() {
                draft.slug = String::new();
            }
        }
        if let Some(v) = input.slug.take() {
            draft.slug = v;
        }
        if let Some(v) = input.alt_titles.take() {
            draft.alt_titles = v;
        }
        if let Some(v) = input.synopsis.take() {
            draft.synopsis_untranslated &= v.trim() == draft.synopsis;
            draft.synopsis = v;
        }
        if let Some(v) = input.synopsis_untranslated {
            draft.synopsis_untranslated = v;
        }
        if let Some(v) = input.share_title.take() {
            draft.share_title = v;
        }
        if let Some(v) = input.share_description.take() {
            draft.share_description = v;
        }
        if let Some(v) = input.show_schedule {
            draft.show_schedule = v;
        }
        if let Some(v) = input.work_type {
            draft.work_type = v;
        }
        if let Some(v) = input.status {
            draft.status = v;
        }
        if let Some(v) = input.original_language.take() {
            draft.original_language = v;
        }
        if let Some(v) = input.origin_country.take() {
            draft.origin_country = v;
        }
        if let Some(v) = input.release_year {
            draft.release_year = v;
        }
        if let Some(v) = input.content_rating {
            draft.content_rating = v;
        }
        if let Some(v) = input.reading_direction {
            draft.reading_direction = v;
        }
        if let Some(v) = input.metadata.take() {
            draft.metadata = v;
        }
        draft.normalize_and_validate()?;
        if input
            .source
            .as_ref()
            .is_some_and(|(_, id)| !is_external_id(id))
        {
            return Err(AppError::validation("source", "invalid id"));
        }

        let genres = input.genre_ids.as_deref().map(dedup);
        let categories = input.category_ids.as_deref().map(dedup);
        let tags = input.tag_ids.as_deref().map(dedup);
        let authors = input.author_ids.as_deref().map(dedup);
        let artists = input.artist_ids.as_deref().map(dedup);
        for (kind, ids, field) in [
            (TaxonomyKind::Genre, &genres, "genreIds"),
            (TaxonomyKind::Category, &categories, "categoryIds"),
            (TaxonomyKind::Tag, &tags, "tagIds"),
        ] {
            if let Some(ids) = ids {
                self.ensure_terms_exist(kind, ids, field).await?;
            }
        }
        if let Some(ids) = &authors {
            self.ensure_creators_exist(ids, "authorIds").await?;
        }
        if let Some(ids) = &artists {
            self.ensure_creators_exist(ids, "artistIds").await?;
        }

        let before_snapshot = match before {
            Some(w) => Some(snapshot(
                w,
                repos::works::relation_ids(&self.db, w.id).await?,
            )),
            None => None,
        };
        let mut tx = self.db.begin().await?;
        let saved = repos::works::upsert(&mut *tx, id, &draft, actor.user_id)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict(format!("slug '{}' is already in use", draft.slug))
                } else {
                    e.into()
                }
            })?;
        for (kind, ids) in [
            (TaxonomyKind::Genre, genres),
            (TaxonomyKind::Category, categories),
            (TaxonomyKind::Tag, tags),
        ] {
            if let Some(ids) = ids {
                repos::works::set_terms(&mut tx, id, kind, &ids).await?;
            }
        }
        if let Some(ids) = authors {
            repos::works::set_creators(&mut tx, id, CreatorRole::Author, &ids).await?;
        }
        if let Some(ids) = artists {
            repos::works::set_creators(&mut tx, id, CreatorRole::Artist, &ids).await?;
        }
        if let Some((source, external_id)) = &input.source {
            repos::sources::link(&mut *tx, id, *source, external_id).await?;
        }
        let mut after_snapshot = snapshot(&saved, repos::works::relation_ids(&mut *tx, id).await?);
        match before_snapshot {
            None => {
                if let Some((source, external_id)) = &input.source {
                    after_snapshot["source"] =
                        json!({ "source": source, "external_id": external_id });
                }
                audit::record(
                    &mut *tx,
                    actor,
                    "work.created",
                    "work",
                    Some(id),
                    json!({ "after": after_snapshot }),
                )
                .await?
            }
            Some(b) => {
                let changes = diff(&b, &after_snapshot);
                if changes.as_object().is_some_and(|o| !o.is_empty()) {
                    audit::record(&mut *tx, actor, "work.updated", "work", Some(id), changes)
                        .await?;
                }
            }
        }
        tx.commit().await?;
        Ok(saved)
    }

    pub async fn create_work(&self, actor: &Actor, input: WorkInput) -> AppResult<Work> {
        actor.require(Permission::WorksManage)?;
        self.save_work(actor, domain::new_id(), None, input).await
    }

    pub async fn update_work(&self, actor: &Actor, id: Uuid, input: WorkInput) -> AppResult<Work> {
        actor.require(Permission::WorksManage)?;
        let before = repos::works::find_by_id(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        if before.deleted_at.is_some() {
            return Err(AppError::Conflict(
                "work is deleted; restore it first".into(),
            ));
        }
        self.save_work(actor, id, Some(&before), input).await
    }

    /// Changes the publication status (publish/unpublish need `works.publish`).
    pub async fn set_work_publication(
        &self,
        actor: &Actor,
        id: Uuid,
        status: PublicationStatus,
    ) -> AppResult<Work> {
        match status {
            PublicationStatus::Archived => actor.require(Permission::WorksManage)?,
            _ => actor.require(Permission::WorksPublish)?,
        };
        let before = repos::works::find_by_id(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        if before.deleted_at.is_some() {
            return Err(AppError::Conflict(
                "work is deleted; restore it first".into(),
            ));
        }
        if before.publication_status == status {
            return Ok(before);
        }
        if status == PublicationStatus::Published && before.off_air {
            return Err(AppError::Conflict("works for adults are off".into()));
        }
        let action = match status {
            PublicationStatus::Published => "work.published",
            PublicationStatus::Draft => "work.unpublished",
            PublicationStatus::Archived => "work.archived",
        };
        let mut tx = self.db.begin().await?;
        let work = repos::works::set_publication(&mut *tx, id, status, actor.user_id).await?;
        audit::record(
            &mut *tx,
            actor,
            action,
            "work",
            Some(id),
            json!({ "publication_status": { "before": before.publication_status, "after": status } }),
        )
        .await?;
        tx.commit().await?;
        Ok(work)
    }

    /// Soft delete (`deleted = true`) or restore.
    pub async fn set_work_deleted(
        &self,
        actor: &Actor,
        id: Uuid,
        deleted: bool,
    ) -> AppResult<Work> {
        actor.require(Permission::WorksManage)?;
        let before = repos::works::find_by_id(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        if before.deleted_at.is_some() == deleted {
            return Ok(before);
        }
        let mut tx = self.db.begin().await?;
        let work = repos::works::set_deleted(&mut *tx, id, deleted, actor.user_id)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict(format!("slug '{}' was reused by another work", before.slug))
                } else {
                    e.into()
                }
            })?;
        let coins_returned = match deleted {
            true => {
                let chapters = repos::content::live_chapter_ids(&mut *tx, id).await?;
                repos::coins::return_unlocks(&mut *tx, &chapters, false, "").await?
            }
            false => 0,
        };
        let action = if deleted {
            "work.deleted"
        } else {
            "work.restored"
        };
        audit::record(
            &mut *tx,
            actor,
            action,
            "work",
            Some(id),
            json!({ "title": before.title, "coinsReturnedTo": coins_returned }),
        )
        .await?;
        tx.commit().await?;
        Ok(work)
    }

    /// Irreversible removal of a work that is already in the trash.
    pub async fn purge_work(&self, actor: &Actor, id: Uuid) -> AppResult<bool> {
        actor.require(Permission::ContentPurge)?;
        let work = repos::works::find_by_id(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        if work.deleted_at.is_none() {
            return Err(AppError::Conflict(
                "only deleted works can be purged".into(),
            ));
        }
        let snap = snapshot(&work, repos::works::relation_ids(&self.db, id).await?);
        let mut tx = self.db.begin().await?;
        let media = repos::works::media_ids(&mut *tx, id).await?;
        repos::works::purge(&mut *tx, id).await?;
        repos::works::soft_delete_media(&mut *tx, &media).await?;
        audit::record(
            &mut *tx,
            actor,
            "work.purged",
            "work",
            Some(id),
            json!({ "before": snap, "media": media.len() }),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Applies one action to many works. Each item is authorized, executed
    /// and audited independently; failures are reported per item.
    pub async fn bulk_work_action(
        &self,
        actor: &Actor,
        ids: &[Uuid],
        action: BulkWorkAction,
    ) -> AppResult<BulkResult> {
        actor.require(Permission::WorksManage)?;
        let ids = dedup(ids);
        if ids.is_empty() || ids.len() > MAX_BULK_ITEMS {
            return Err(AppError::validation(
                "ids",
                &format!("provide 1 to {MAX_BULK_ITEMS} ids"),
            ));
        }
        let mut result = BulkResult::default();
        for id in ids {
            let outcome = match action {
                BulkWorkAction::Publish => {
                    self.set_work_publication(actor, id, PublicationStatus::Published)
                        .await
                }
                BulkWorkAction::Unpublish => {
                    self.set_work_publication(actor, id, PublicationStatus::Draft)
                        .await
                }
                BulkWorkAction::Archive => {
                    self.set_work_publication(actor, id, PublicationStatus::Archived)
                        .await
                }
                BulkWorkAction::Delete => self.set_work_deleted(actor, id, true).await,
                BulkWorkAction::Restore => self.set_work_deleted(actor, id, false).await,
            };
            match outcome {
                Ok(_) => result.succeeded.push(id),
                Err(e) => result.failed.push(BulkFailure {
                    id,
                    code: error_code(&e),
                    message: e.to_string(),
                }),
            }
        }
        Ok(result)
    }

    // ----- taxonomies -----------------------------------------------------

    pub async fn save_term(
        &self,
        actor: &Actor,
        kind: TaxonomyKind,
        id: Option<Uuid>,
        input: NamedInput,
    ) -> AppResult<Term> {
        actor.require(Permission::TaxonomyManage)?;
        let before = match id {
            Some(id) => Some(
                repos::terms::find(&self.db, kind, id)
                    .await?
                    .ok_or(AppError::NotFound("term"))?,
            ),
            None => None,
        };
        let name = input
            .name
            .or_else(|| before.as_ref().map(|t| t.name.clone()));
        let name = name.ok_or_else(|| AppError::validation("name", "required"))?;
        let slug = input
            .slug
            .or_else(|| before.as_ref().map(|t| t.slug.clone()))
            .unwrap_or_default();
        let (slug, name) = normalize_named(&slug, &name, 80)?;
        let description = input
            .description
            .or_else(|| before.as_ref().map(|t| t.description.clone()))
            .unwrap_or_default()
            .trim()
            .to_string();
        validate_len("description", &description, 0, 1000)?;
        let id = id.unwrap_or_else(domain::new_id);
        let mut tx = self.db.begin().await?;
        let term = repos::terms::upsert(&mut *tx, kind, id, &slug, &name, &description)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict(format!("slug '{slug}' is already in use"))
                } else {
                    e.into()
                }
            })?;
        let after = serde_json::to_value(&term).unwrap_or_default();
        let changes = match &before {
            Some(b) => diff(&serde_json::to_value(b).unwrap_or_default(), &after),
            None => json!({ "after": after }),
        };
        let action = format!(
            "{}.{}",
            kind.as_str(),
            if before.is_some() {
                "updated"
            } else {
                "created"
            }
        );
        audit::record(&mut *tx, actor, &action, kind.as_str(), Some(id), changes).await?;
        tx.commit().await?;
        self.term_cache.invalidate(kind);
        Ok(term)
    }

    pub async fn set_term_deleted(
        &self,
        actor: &Actor,
        kind: TaxonomyKind,
        id: Uuid,
        deleted: bool,
    ) -> AppResult<Term> {
        actor.require(Permission::TaxonomyManage)?;
        let mut tx = self.db.begin().await?;
        let term = repos::terms::set_deleted(&mut *tx, kind, id, deleted)
            .await?
            .ok_or(AppError::NotFound("term"))?;
        let action = format!(
            "{}.{}",
            kind.as_str(),
            if deleted { "deleted" } else { "restored" }
        );
        audit::record(
            &mut *tx,
            actor,
            &action,
            kind.as_str(),
            Some(id),
            json!({ "name": term.name }),
        )
        .await?;
        tx.commit().await?;
        self.term_cache.invalidate(kind);
        Ok(term)
    }

    // ----- creators -------------------------------------------------------

    pub async fn list_creators(
        &self,
        actor: &Actor,
        search: Option<String>,
        include_deleted: bool,
        only_deleted: bool,
        page: PageRequest,
    ) -> AppResult<Page<domain::catalog::Creator>> {
        if include_deleted || only_deleted {
            actor.require(Permission::TaxonomyManage)?;
        }
        let size = page.size()?;
        let q = CreatorQuery {
            search,
            include_deleted,
            only_deleted,
            after: page.cursor::<CreatorCursor>()?.map(|c| (c.0, c.1)),
            limit: size + 1,
        };
        // the page and the total are independent: one round trip of latency
        let mut count_q = q.clone();
        count_q.after = None;
        let (rows, total) = tokio::try_join!(
            repos::creators::search(&self.db, &q),
            repos::creators::count(&self.db, &count_q),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |c| encode_cursor(&CreatorCursor(c.name.to_lowercase(), c.id)),
            |c| c,
        ))
    }

    pub async fn get_creator(
        &self,
        actor: &Actor,
        id: Uuid,
    ) -> AppResult<Option<domain::catalog::Creator>> {
        let c = repos::creators::find(&self.db, id).await?;
        Ok(c.filter(|c| c.deleted_at.is_none() || actor.has(Permission::TaxonomyManage)))
    }

    pub async fn save_creator(
        &self,
        actor: &Actor,
        id: Option<Uuid>,
        input: NamedInput,
    ) -> AppResult<domain::catalog::Creator> {
        actor.require(Permission::TaxonomyManage)?;
        let before = match id {
            Some(id) => Some(
                repos::creators::find(&self.db, id)
                    .await?
                    .ok_or(AppError::NotFound("creator"))?,
            ),
            None => None,
        };
        let name = input
            .name
            .or_else(|| before.as_ref().map(|c| c.name.clone()))
            .ok_or_else(|| AppError::validation("name", "required"))?;
        let slug = input
            .slug
            .or_else(|| before.as_ref().map(|c| c.slug.clone()))
            .unwrap_or_default();
        let (slug, name) = normalize_named(&slug, &name, 200)?;
        let bio = input
            .description
            .or_else(|| before.as_ref().map(|c| c.bio.clone()))
            .unwrap_or_default()
            .trim()
            .to_string();
        validate_len("bio", &bio, 0, 5000)?;
        let alt_names = clean_list(
            &input
                .alt_names
                .or_else(|| before.as_ref().map(|c| c.alt_names.clone()))
                .unwrap_or_default(),
            20,
            200,
        );
        let id = id.unwrap_or_else(domain::new_id);
        let mut tx = self.db.begin().await?;
        let creator = repos::creators::upsert(&mut *tx, id, &slug, &name, &alt_names, &bio)
            .await
            .map_err(|e| {
                if infrastructure::db::is_unique_violation(&e) {
                    AppError::Conflict(format!("slug '{slug}' is already in use"))
                } else {
                    e.into()
                }
            })?;
        let after = serde_json::to_value(&creator).unwrap_or_default();
        let changes = match &before {
            Some(b) => diff(&serde_json::to_value(b).unwrap_or_default(), &after),
            None => json!({ "after": after }),
        };
        let action = if before.is_some() {
            "creator.updated"
        } else {
            "creator.created"
        };
        audit::record(&mut *tx, actor, action, "creator", Some(id), changes).await?;
        tx.commit().await?;
        Ok(creator)
    }

    pub async fn set_creator_deleted(
        &self,
        actor: &Actor,
        id: Uuid,
        deleted: bool,
    ) -> AppResult<domain::catalog::Creator> {
        actor.require(Permission::TaxonomyManage)?;
        let mut tx = self.db.begin().await?;
        let c = repos::creators::set_deleted(&mut *tx, id, deleted)
            .await?
            .ok_or(AppError::NotFound("creator"))?;
        let action = if deleted {
            "creator.deleted"
        } else {
            "creator.restored"
        };
        audit::record(
            &mut *tx,
            actor,
            action,
            "creator",
            Some(id),
            json!({ "name": c.name }),
        )
        .await?;
        tx.commit().await?;
        Ok(c)
    }
}
