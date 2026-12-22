//! Highlights, collections and notices of the reader's home page.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use domain::{
    audit::diff,
    catalog::{normalize_named, Work},
    showcase::*,
    validation::validate_len,
    Permission,
};
use infrastructure::repos::{
    self,
    works::{WorkQuery, WorkSort},
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{audit, catalog_admin::dedup, Actor, App, AppError, AppResult};

pub struct CollectionInput {
    pub title: String,
    /// Generated from the title when empty (new collections) or kept.
    pub slug: Option<String>,
    pub description: String,
    pub is_published: bool,
    pub work_ids: Vec<Uuid>,
    /// Who made the list it comes from; only for new collections.
    pub credit: Option<Uuid>,
}

pub struct AnnouncementInput {
    pub message: String,
    pub tone: AnnouncementTone,
    pub link_url: Option<String>,
    pub link_label: Option<String>,
    /// Now, when omitted.
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn to_json(v: &impl serde::Serialize) -> Value {
    serde_json::to_value(v).unwrap_or_default()
}

/// Distinct works within the limit, all of them existing.
async fn check_works(
    conn: &mut infrastructure::db::PgConnection,
    ids: &[Uuid],
    max: usize,
) -> AppResult<Vec<Uuid>> {
    let ids = dedup(ids);
    if ids.len() > max {
        return Err(AppError::validation(
            "workIds",
            &format!("at most {max} works"),
        ));
    }
    if repos::showcase::count_live_works(conn, &ids).await? != ids.len() as i64 {
        return Err(AppError::validation("workIds", "unknown or deleted work"));
    }
    Ok(ids)
}

impl App {
    // ----- highlights ---------------------------------------------------------

    /// The chosen highlights readers can open or, without any, the most
    /// popular works.
    pub async fn featured_works(&self, limit: i32) -> AppResult<Vec<Work>> {
        let limit = i64::from(limit.clamp(1, MAX_FEATURED as i32));
        let chosen = repos::showcase::featured(&self.db, true, limit).await?;
        if !chosen.is_empty() {
            return Ok(chosen);
        }
        let popular = repos::works::search(
            &self.db,
            &WorkQuery {
                sort: WorkSort::Popular,
                limit,
                ..Default::default()
            },
        )
        .await?;
        Ok(popular.into_iter().map(|w| w.work).collect())
    }

    /// What was chosen, including works readers can't open yet.
    pub async fn featured_selection(&self, actor: &Actor) -> AppResult<Vec<Work>> {
        actor.require(Permission::ShowcaseManage)?;
        Ok(repos::showcase::featured(&self.db, false, MAX_FEATURED as i64).await?)
    }

    /// Replaces the highlights; an empty list goes back to automatic.
    pub async fn set_featured_works(&self, actor: &Actor, ids: &[Uuid]) -> AppResult<Vec<Work>> {
        actor.require(Permission::ShowcaseManage)?;
        let mut tx = self.db.begin().await?;
        repos::showcase::lock(&mut tx).await?;
        let ids = check_works(&mut tx, ids, MAX_FEATURED).await?;
        let titles = |works: &[Work]| works.iter().map(|w| w.title.clone()).collect::<Vec<_>>();
        let before = repos::showcase::featured(&mut *tx, false, MAX_FEATURED as i64).await?;
        repos::showcase::set_featured(&mut tx, &ids).await?;
        let after = repos::showcase::featured(&mut *tx, false, MAX_FEATURED as i64).await?;
        audit::record(
            &mut *tx,
            actor,
            "showcase.featured",
            "showcase",
            None,
            diff(
                &json!({ "works": titles(&before) }),
                &json!({ "works": titles(&after) }),
            ),
        )
        .await?;
        tx.commit().await?;
        Ok(after)
    }

    // ----- collections --------------------------------------------------------

    /// Published collections with something to read; all of them with
    /// `include_hidden` (for who manages the showcase). With `work`, only the
    /// ones that have it.
    pub async fn collections(
        &self,
        actor: &Actor,
        include_hidden: bool,
        work: Option<Uuid>,
        limit: i32,
    ) -> AppResult<Vec<Collection>> {
        if include_hidden {
            actor.require(Permission::ShowcaseManage)?;
        }
        let limit = i64::from(limit).clamp(1, MAX_COLLECTIONS);
        Ok(repos::showcase::collections(&self.db, !include_hidden, work, limit).await?)
    }

    /// Unpublished collections only for who manages the showcase.
    pub async fn collection(
        &self,
        actor: &Actor,
        id: Option<Uuid>,
        slug: Option<&str>,
    ) -> AppResult<Option<Collection>> {
        let found = match (id, slug) {
            (Some(id), _) => repos::showcase::find_collection(&self.db, id).await?,
            (None, Some(slug)) => repos::showcase::find_collection_by_slug(&self.db, slug).await?,
            (None, None) => return Err(AppError::validation("id", "provide id or slug")),
        };
        Ok(found.filter(|c| c.is_published || actor.has(Permission::ShowcaseManage)))
    }

    pub async fn works_of_collections(
        &self,
        ids: &[Uuid],
        include_hidden: bool,
        limit: i64,
    ) -> AppResult<HashMap<Uuid, Vec<Work>>> {
        Ok(repos::showcase::works_of(&self.db, ids, !include_hidden, limit).await?)
    }

    pub async fn collection_work_counts(
        &self,
        ids: &[Uuid],
        include_hidden: bool,
    ) -> AppResult<HashMap<Uuid, i64>> {
        Ok(repos::showcase::work_counts(&self.db, ids, !include_hidden).await?)
    }

    pub async fn save_collection(
        &self,
        actor: &Actor,
        id: Option<Uuid>,
        input: CollectionInput,
    ) -> AppResult<Collection> {
        actor.require(Permission::ShowcaseManage)?;
        let mut tx = self.db.begin().await?;
        repos::showcase::lock(&mut tx).await?;
        let before = match id {
            Some(id) => Some(
                repos::showcase::find_collection(&mut *tx, id)
                    .await?
                    .ok_or(AppError::NotFound("collection"))?,
            ),
            None if repos::showcase::count_collections(&mut *tx).await? >= MAX_COLLECTIONS => {
                return Err(AppError::Conflict(format!(
                    "at most {MAX_COLLECTIONS} collections"
                )))
            }
            None => None,
        };
        let slug = clean(input.slug)
            .or_else(|| before.as_ref().map(|c| c.slug.clone()))
            .unwrap_or_default();
        let (slug, title) = normalize_named(&slug, &input.title, 80)?;
        let description = input.description.trim().to_string();
        validate_len("description", &description, 0, 500)?;
        let works = check_works(&mut tx, &input.work_ids, MAX_COLLECTION_WORKS).await?;

        let id = id.unwrap_or_else(domain::new_id);
        let works_before = repos::showcase::collection_work_ids(&mut *tx, id).await?;
        let now = Utc::now();
        let saved = repos::showcase::upsert_collection(
            &mut *tx,
            &Collection {
                id,
                slug: slug.clone(),
                title,
                description,
                is_published: input.is_published,
                credit_user_id: input.credit,
                created_at: now,
                updated_at: now,
            },
        )
        .await
        .map_err(|e| {
            if infrastructure::db::is_unique_violation(&e) {
                AppError::Conflict(format!("slug '{slug}' is already in use"))
            } else {
                e.into()
            }
        })?;
        repos::showcase::set_collection_works(&mut tx, id, &works).await?;

        let snapshot = |c: &Collection, works: &[Uuid]| {
            let mut v = to_json(c);
            v["works"] = json!(works);
            v
        };
        let after = snapshot(&saved, &works);
        let (action, changes) = match &before {
            Some(b) => (
                "collection.updated",
                diff(&snapshot(b, &works_before), &after),
            ),
            None => ("collection.created", json!({ "after": after })),
        };
        audit::record(&mut *tx, actor, action, "collection", Some(id), changes).await?;
        tx.commit().await?;
        Ok(saved)
    }

    /// A new draft collection with the texts and the first works of a public
    /// list, crediting who made it.
    pub async fn copy_list_to_collection(
        &self,
        actor: &Actor,
        list: Uuid,
    ) -> AppResult<Collection> {
        actor.require(Permission::ShowcaseManage)?;
        let list = repos::reading_lists::find(&self.db, list)
            .await?
            .filter(|l| l.listed)
            .ok_or(AppError::NotFound("list"))?;
        let works =
            repos::reading_lists::works(&self.db, list.id, None, MAX_COLLECTION_WORKS as i64)
                .await?;
        let base = match domain::validation::slugify(&list.title) {
            s if s.is_empty() => "lista".to_string(),
            s => s,
        };
        let mut slug = base.clone();
        let mut n = 1;
        while repos::showcase::find_collection_by_slug(&self.db, &slug)
            .await?
            .is_some()
        {
            n += 1;
            slug = format!("{base}-{n}");
        }
        let input = CollectionInput {
            title: list.title,
            slug: Some(slug),
            description: list.description,
            is_published: false,
            work_ids: works.into_iter().map(|(_, w)| w.id).collect(),
            credit: Some(list.user_id),
        };
        self.save_collection(actor, None, input).await
    }

    /// Deletes the list, not its works. The audit log keeps what it had.
    pub async fn delete_collection(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(Permission::ShowcaseManage)?;
        let mut tx = self.db.begin().await?;
        repos::showcase::lock(&mut tx).await?;
        let works = repos::showcase::collection_work_ids(&mut *tx, id).await?;
        let c = repos::showcase::delete_collection(&mut *tx, id)
            .await?
            .ok_or(AppError::NotFound("collection"))?;
        let mut before = to_json(&c);
        before["works"] = json!(works);
        audit::record(
            &mut *tx,
            actor,
            "collection.deleted",
            "collection",
            Some(id),
            json!({ "before": before }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// The listed collections come first; any other keeps its place after them.
    pub async fn reorder_collections(
        &self,
        actor: &Actor,
        ids: &[Uuid],
    ) -> AppResult<Vec<Collection>> {
        actor.require(Permission::ShowcaseManage)?;
        let mut tx = self.db.begin().await?;
        repos::showcase::lock(&mut tx).await?;
        let titles = |list: &[Collection]| list.iter().map(|c| c.title.clone()).collect::<Vec<_>>();
        let before = repos::showcase::collections(&mut *tx, false, None, MAX_COLLECTIONS).await?;
        repos::showcase::order_collections(&mut *tx, ids).await?;
        let after = repos::showcase::collections(&mut *tx, false, None, MAX_COLLECTIONS).await?;
        audit::record(
            &mut *tx,
            actor,
            "showcase.collections_reordered",
            "showcase",
            None,
            diff(
                &json!({ "order": titles(&before) }),
                &json!({ "order": titles(&after) }),
            ),
        )
        .await?;
        tx.commit().await?;
        Ok(after)
    }

    // ----- notices ------------------------------------------------------------

    /// The notices on show; with `all`, also past and future ones.
    pub async fn announcements(&self, actor: &Actor, all: bool) -> AppResult<Vec<Announcement>> {
        if all {
            actor.require(Permission::ShowcaseManage)?;
        }
        Ok(repos::showcase::announcements(&self.db, !all).await?)
    }

    pub async fn save_announcement(
        &self,
        actor: &Actor,
        id: Option<Uuid>,
        input: AnnouncementInput,
    ) -> AppResult<Announcement> {
        actor.require(Permission::ShowcaseManage)?;
        let mut tx = self.db.begin().await?;
        repos::showcase::lock(&mut tx).await?;
        let before = match id {
            Some(id) => Some(
                repos::showcase::find_announcement(&mut *tx, id)
                    .await?
                    .ok_or(AppError::NotFound("announcement"))?,
            ),
            None if repos::showcase::count_announcements(&mut *tx).await? >= MAX_ANNOUNCEMENTS => {
                return Err(AppError::Conflict(format!(
                    "at most {MAX_ANNOUNCEMENTS} announcements; delete old ones"
                )))
            }
            None => None,
        };
        let now = Utc::now();
        let link_url = clean(input.link_url);
        let draft = Announcement {
            id: id.unwrap_or_else(domain::new_id),
            message: input.message.trim().to_string(),
            tone: input.tone,
            link_label: clean(input.link_label).filter(|_| link_url.is_some()),
            link_url,
            starts_at: input
                .starts_at
                .or_else(|| before.as_ref().map(|a| a.starts_at))
                .unwrap_or(now),
            ends_at: input.ends_at,
            created_at: now,
            updated_at: now,
        };
        draft.validate()?;
        let saved = repos::showcase::upsert_announcement(&mut *tx, &draft).await?;
        let after = to_json(&saved);
        let (action, changes) = match &before {
            Some(b) => ("announcement.updated", diff(&to_json(b), &after)),
            None => ("announcement.created", json!({ "after": after })),
        };
        audit::record(
            &mut *tx,
            actor,
            action,
            "announcement",
            Some(saved.id),
            changes,
        )
        .await?;
        tx.commit().await?;
        Ok(saved)
    }

    pub async fn delete_announcement(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(Permission::ShowcaseManage)?;
        let mut tx = self.db.begin().await?;
        let a = repos::showcase::delete_announcement(&mut *tx, id)
            .await?
            .ok_or(AppError::NotFound("announcement"))?;
        audit::record(
            &mut *tx,
            actor,
            "announcement.deleted",
            "announcement",
            Some(id),
            json!({ "before": to_json(&a) }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
