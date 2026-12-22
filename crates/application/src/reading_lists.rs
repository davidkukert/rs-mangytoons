//! Lists of works made by readers.

use std::collections::HashMap;

use domain::{catalog::Work, reading_list::*, validation::validate_len};
use infrastructure::repos;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    pagination::{encode_cursor, Page, PageRequest},
    Actor, App, AppError, AppResult,
};

#[derive(Serialize, Deserialize)]
struct PositionCursor(i32, Uuid);

const LIST: AppError = AppError::NotFound("list");

fn texts(title: &str, description: &str) -> AppResult<(String, String)> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let description = description.trim().to_string();
    validate_len("title", &title, 1, MAX_LIST_TITLE)?;
    validate_len("description", &description, 0, MAX_LIST_DESCRIPTION)?;
    Ok((title, description))
}

impl App {
    /// The most recently changed first.
    pub async fn my_lists(&self, actor: &Actor) -> AppResult<Vec<ReadingList>> {
        let user = actor.require_user()?;
        Ok(repos::reading_lists::of_user(&self.db, user).await?)
    }

    /// Ids of the actor's lists that have the work.
    pub async fn my_lists_with(&self, actor: &Actor, work: Uuid) -> AppResult<Vec<Uuid>> {
        let user = actor.require_user()?;
        Ok(repos::reading_lists::with_work(&self.db, user, work).await?)
    }

    /// `None` when it does not exist or belongs to someone else.
    pub async fn reading_list(&self, actor: &Actor, id: Uuid) -> AppResult<Option<ReadingList>> {
        Ok(repos::reading_lists::find(&self.db, id)
            .await?
            .filter(|l| actor.user_id == Some(l.user_id)))
    }

    /// Only call it with lists the actor can see.
    pub async fn works_of_list(&self, id: Uuid, page: PageRequest) -> AppResult<Page<Work>> {
        let size = page.size()?;
        let after = page.cursor::<PositionCursor>()?.map(|c| (c.0, c.1));
        let (rows, previews) = tokio::try_join!(
            repos::reading_lists::works(&self.db, id, after, size + 1),
            repos::reading_lists::previews(&self.db, std::slice::from_ref(&id), 1),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            previews.get(&id).map_or(0, |p| p.0),
            |(position, w)| encode_cursor(&PositionCursor(*position, w.id)),
            |(_, w)| w,
        ))
    }

    /// `(readable works, the first ones)` of each list.
    pub async fn list_previews(
        &self,
        ids: &[Uuid],
        limit: i64,
    ) -> AppResult<HashMap<Uuid, (i64, Vec<Work>)>> {
        Ok(repos::reading_lists::previews(&self.db, ids, limit).await?)
    }

    pub async fn save_list(
        &self,
        actor: &Actor,
        id: Option<Uuid>,
        title: &str,
        description: &str,
    ) -> AppResult<ReadingList> {
        let user = actor.require_user()?;
        let (title, description) = texts(title, description)?;
        let mut tx = self.db.begin().await?;
        let saved = match id {
            Some(id) => {
                repos::reading_lists::lock(&mut *tx, id)
                    .await?
                    .filter(|l| l.user_id == user)
                    .ok_or(LIST)?;
                repos::reading_lists::update(&mut *tx, id, &title, &description).await?
            }
            None => {
                if repos::reading_lists::lock_and_count(&mut tx, user).await? >= MAX_LISTS {
                    return Err(AppError::Conflict(format!("at most {MAX_LISTS} lists")));
                }
                repos::reading_lists::insert(&mut *tx, user, &title, &description).await?
            }
        };
        tx.commit().await?;
        Ok(saved)
    }

    pub async fn delete_list(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        let user = actor.require_user()?;
        let mut tx = self.db.begin().await?;
        repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| l.user_id == user)
            .ok_or(LIST)?;
        repos::reading_lists::delete(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Adds the work at the end or takes it out. Repeating changes nothing.
    pub async fn set_work_in_list(
        &self,
        actor: &Actor,
        id: Uuid,
        work: Uuid,
        present: bool,
    ) -> AppResult<ReadingList> {
        let user = actor.require_user()?;
        if present {
            repos::works::find_by_id(&self.db, work)
                .await?
                .filter(|w| w.is_publicly_visible())
                .ok_or(AppError::NotFound("work"))?;
        }
        let mut tx = self.db.begin().await?;
        let list = repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| l.user_id == user)
            .ok_or(LIST)?;
        let changed = if present {
            repos::reading_lists::add(&mut *tx, id, work).await?
        } else {
            repos::reading_lists::remove(&mut *tx, id, work).await?
        };
        if !changed {
            return Ok(list);
        }
        if present && repos::reading_lists::size(&mut *tx, id).await? > MAX_LIST_WORKS {
            return Err(AppError::Conflict(format!(
                "at most {MAX_LIST_WORKS} works"
            )));
        }
        let list = repos::reading_lists::touch(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(list)
    }

    /// The given works first, in this order. Works that left the list in the
    /// meantime are ignored and the ones that entered stay at the end.
    pub async fn reorder_list(
        &self,
        actor: &Actor,
        id: Uuid,
        works: &[Uuid],
    ) -> AppResult<ReadingList> {
        let user = actor.require_user()?;
        if works.len() > MAX_LIST_WORKS as usize {
            return Err(AppError::validation("workIds", "too many works"));
        }
        let works = crate::catalog_admin::dedup(works);
        let mut tx = self.db.begin().await?;
        repos::reading_lists::lock(&mut *tx, id)
            .await?
            .filter(|l| l.user_id == user)
            .ok_or(LIST)?;
        repos::reading_lists::reorder(&mut *tx, id, &works).await?;
        let list = repos::reading_lists::touch(&mut *tx, id).await?;
        tx.commit().await?;
        Ok(list)
    }
}
