//! Catalog queries: works, taxonomies and creators.

use std::collections::HashMap;

use domain::{
    catalog::{
        Creator, CreatorRole, PublicationStatus, TaxonomyKind, Term, Work, WorkStatus, WorkType,
    },
    Permission,
};
pub use infrastructure::repos::works::WorkSort;
use infrastructure::repos::{
    self,
    works::{Visibility, WorkQuery},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    pagination::{encode_cursor, Page, PageRequest},
    Actor, App, AppError, AppResult,
};

#[derive(Debug, Clone, Default)]
pub struct WorkFilter {
    pub search: Option<String>,
    pub types: Vec<WorkType>,
    pub statuses: Vec<WorkStatus>,
    pub genre_ids: Vec<Uuid>,
    pub without_genre_ids: Vec<Uuid>,
    pub category_ids: Vec<Uuid>,
    pub tag_ids: Vec<Uuid>,
    pub creator_id: Option<Uuid>,
    pub group_id: Option<Uuid>,
    pub language: Option<String>,
    /// Administrative filters (require `works.manage`).
    pub publication_statuses: Vec<PublicationStatus>,
    pub include_deleted: bool,
    pub only_deleted: bool,
}

impl WorkFilter {
    fn is_administrative(&self) -> bool {
        self.include_deleted
            || self.only_deleted
            || self
                .publication_statuses
                .iter()
                .any(|p| *p != PublicationStatus::Published)
    }
}

#[derive(Serialize, Deserialize)]
struct WorkCursor {
    s: String,
    v: String,
    id: Uuid,
}

fn sort_tag(sort: WorkSort) -> String {
    format!("{sort:?}")
}

impl App {
    /// Paginated, filtered work listing. Anonymous users and readers only see
    /// published, non-deleted works.
    pub async fn list_works(
        &self,
        actor: &Actor,
        filter: WorkFilter,
        sort: WorkSort,
        page: PageRequest,
    ) -> AppResult<Page<Work>> {
        if filter.is_administrative() {
            actor.require(Permission::WorksManage)?;
        }
        if let Some(search) = &filter.search {
            if search.chars().count() > 200 {
                return Err(AppError::validation(
                    "search",
                    "must have at most 200 characters",
                ));
            }
        }
        let size = page.size()?;
        let after = match page.cursor::<WorkCursor>()? {
            Some(c) if c.s != sort_tag(sort) => {
                return Err(AppError::validation(
                    "after",
                    "cursor does not match sort order",
                ))
            }
            Some(c) => Some((c.v, c.id)),
            None => None,
        };
        let mut query = WorkQuery {
            search: filter.search,
            forgiving: false,
            types: filter.types,
            statuses: filter.statuses,
            genre_ids: filter.genre_ids,
            without_genre_ids: filter.without_genre_ids,
            category_ids: filter.category_ids,
            tag_ids: filter.tag_ids,
            creator_id: filter.creator_id,
            group_id: filter.group_id,
            language: filter.language,
            visibility: Visibility {
                include_off_air: !filter.publication_statuses.is_empty()
                    && actor.has(Permission::WorksManage),
                publication: filter.publication_statuses,
                include_deleted: filter.include_deleted,
                only_deleted: filter.only_deleted,
            },
            sort,
            after,
            limit: size + 1,
        };
        // the page and the total are independent: one round trip of latency
        let mut count_q = query.clone();
        count_q.after = None;
        let (mut rows, mut total) = tokio::try_join!(
            repos::works::search(&self.db, &query),
            repos::works::count(&self.db, &count_q),
        )?;
        // nothing has it as typed: maybe it was mistyped
        if total == 0 && query.search.is_some() {
            query.forgiving = true;
            count_q.forgiving = true;
            (rows, total) = tokio::try_join!(
                repos::works::search(&self.db, &query),
                repos::works::count(&self.db, &count_q),
            )?;
        }
        let tag = sort_tag(sort);
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |r| {
                encode_cursor(&WorkCursor {
                    s: tag.clone(),
                    v: r.sort_key.clone(),
                    id: r.work.id,
                })
            },
            |r| r.work,
        ))
    }

    /// Whether the actor may see `work` (published + live, or editorial access).
    pub fn can_view_work(&self, actor: &Actor, work: &Work) -> bool {
        work.is_publicly_visible()
            || actor.has(Permission::WorksManage)
            || (work.deleted_at.is_none() && actor.translates(work.id))
    }

    pub async fn get_work(&self, actor: &Actor, id: Uuid) -> AppResult<Option<Work>> {
        let work = repos::works::find_by_id(&self.db, id).await?;
        Ok(work.filter(|w| self.can_view_work(actor, w)))
    }

    pub async fn get_work_by_slug(&self, actor: &Actor, slug: &str) -> AppResult<Option<Work>> {
        let work = repos::works::find_by_slug(&self.db, slug).await?;
        Ok(work.filter(|w| self.can_view_work(actor, w)))
    }

    /// Lists genres, categories or tags. Deleted terms only for taxonomy managers.
    pub async fn list_terms(
        &self,
        actor: &Actor,
        kind: TaxonomyKind,
        include_deleted: bool,
    ) -> AppResult<Vec<Term>> {
        if include_deleted {
            actor.require(Permission::TaxonomyManage)?;
            return Ok(repos::terms::list(&self.db, kind, true).await?);
        }
        if let Some(cached) = self.term_cache.get(kind) {
            return Ok(cached.as_ref().clone());
        }
        let terms = repos::terms::list(&self.db, kind, false).await?;
        Ok(self.term_cache.put(kind, terms).as_ref().clone())
    }

    /// Batch loader: terms per work.
    pub async fn terms_for_works(
        &self,
        kind: TaxonomyKind,
        work_ids: &[Uuid],
    ) -> AppResult<HashMap<Uuid, Vec<Term>>> {
        Ok(repos::terms::for_works(&self.db, kind, work_ids).await?)
    }

    /// Batch loader: creators per work for a role.
    pub async fn creators_for_works(
        &self,
        role: CreatorRole,
        work_ids: &[Uuid],
    ) -> AppResult<HashMap<Uuid, Vec<Creator>>> {
        Ok(repos::works::creators_for_works(&self.db, work_ids, role).await?)
    }
}

impl App {
    /// Works by id regardless of visibility (callers filter with [`App::can_view_work`]).
    pub async fn works_by_ids(&self, ids: &[Uuid]) -> AppResult<Vec<Work>> {
        Ok(repos::works::find_many(&self.db, ids).await?)
    }
}
