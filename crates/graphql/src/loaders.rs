//! Request-scoped DataLoaders that batch relationship lookups (avoids N+1).

use std::{collections::HashMap, sync::Arc};

use application::{App, AppError};
use async_graphql::dataloader::{DataLoader, Loader};
use domain::catalog::{Creator, CreatorRole, TaxonomyKind, Term};
use uuid::Uuid;

use crate::error::to_gql;

pub type LoadError = Arc<AppError>;

pub fn load_err(e: LoadError) -> async_graphql::Error {
    match Arc::try_unwrap(e) {
        Ok(err) => to_gql(err),
        Err(shared) => to_gql(clone_err(&shared)),
    }
}

fn clone_err(e: &AppError) -> AppError {
    match e {
        AppError::Validation(f) => AppError::Validation(f.clone()),
        AppError::Unauthenticated => AppError::Unauthenticated,
        AppError::Forbidden => AppError::Forbidden,
        AppError::NotFound(w) => AppError::NotFound(w),
        AppError::Conflict(m) => AppError::Conflict(m.clone()),
        AppError::RateLimited { retry_after_secs } => AppError::RateLimited {
            retry_after_secs: *retry_after_secs,
        },
        AppError::Internal(m) => AppError::Internal(m.clone()),
    }
}

pub struct CatalogLoader {
    app: App,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkTermsKey(pub TaxonomyKind, pub Uuid);

impl Loader<WorkTermsKey> for CatalogLoader {
    type Value = Vec<Term>;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[WorkTermsKey],
    ) -> Result<HashMap<WorkTermsKey, Vec<Term>>, LoadError> {
        let mut out = HashMap::new();
        for kind in TaxonomyKind::ALL {
            let ids: Vec<Uuid> = keys.iter().filter(|k| k.0 == *kind).map(|k| k.1).collect();
            if ids.is_empty() {
                continue;
            }
            let mut found = self
                .app
                .terms_for_works(*kind, &ids)
                .await
                .map_err(Arc::new)?;
            for id in ids {
                out.insert(
                    WorkTermsKey(*kind, id),
                    found.remove(&id).unwrap_or_default(),
                );
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkCreatorsKey(pub CreatorRole, pub Uuid);

impl Loader<WorkCreatorsKey> for CatalogLoader {
    type Value = Vec<Creator>;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[WorkCreatorsKey],
    ) -> Result<HashMap<WorkCreatorsKey, Vec<Creator>>, LoadError> {
        let mut out = HashMap::new();
        for role in CreatorRole::ALL {
            let ids: Vec<Uuid> = keys.iter().filter(|k| k.0 == *role).map(|k| k.1).collect();
            if ids.is_empty() {
                continue;
            }
            let mut found = self
                .app
                .creators_for_works(*role, &ids)
                .await
                .map_err(Arc::new)?;
            for id in ids {
                out.insert(
                    WorkCreatorsKey(*role, id),
                    found.remove(&id).unwrap_or_default(),
                );
            }
        }
        Ok(out)
    }
}

/// Stored media by id (covers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MediaKey(pub Uuid);

impl Loader<MediaKey> for CatalogLoader {
    type Value = domain::content::Media;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[MediaKey],
    ) -> Result<HashMap<MediaKey, domain::content::Media>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let list = self.app.media_by_ids(&ids).await.map_err(Arc::new)?;
        Ok(list.into_iter().map(|m| (MediaKey(m.id), m)).collect())
    }
}

/// Number of public chapters of a work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChapterCountKey(pub Uuid);

impl Loader<ChapterCountKey> for CatalogLoader {
    type Value = i64;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[ChapterCountKey],
    ) -> Result<HashMap<ChapterCountKey, i64>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self
            .app
            .public_chapter_counts(&ids)
            .await
            .map_err(Arc::new)?;
        Ok(ids
            .into_iter()
            .map(|id| (ChapterCountKey(id), found.get(&id).copied().unwrap_or(0)))
            .collect())
    }
}

/// Latest public chapter of a work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LatestChapterKey(pub Uuid);

impl Loader<LatestChapterKey> for CatalogLoader {
    type Value = domain::content::Chapter;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[LatestChapterKey],
    ) -> Result<HashMap<LatestChapterKey, domain::content::Chapter>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self
            .app
            .latest_public_chapters(&ids)
            .await
            .map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|(k, v)| (LatestChapterKey(k), v))
            .collect())
    }
}

/// Chapter by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChapterKey(pub Uuid);

impl Loader<ChapterKey> for CatalogLoader {
    type Value = domain::content::Chapter;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[ChapterKey],
    ) -> Result<HashMap<ChapterKey, domain::content::Chapter>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let list = self.app.chapters_by_ids(&ids).await.map_err(Arc::new)?;
        Ok(list.into_iter().map(|c| (ChapterKey(c.id), c)).collect())
    }
}

pub struct UserLoader {
    app: App,
}

/// Role keys of a user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UserRolesKey(pub Uuid);

impl Loader<UserRolesKey> for UserLoader {
    type Value = Vec<String>;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[UserRolesKey],
    ) -> Result<HashMap<UserRolesKey, Vec<String>>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let mut found = self.app.roles_for_users(&ids).await.map_err(Arc::new)?;
        Ok(ids
            .into_iter()
            .map(|id| (UserRolesKey(id), found.remove(&id).unwrap_or_default()))
            .collect())
    }
}

/// Basic user record by id (e.g. audit log actors).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UserKey(pub Uuid);

impl Loader<UserKey> for UserLoader {
    type Value = domain::identity::User;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[UserKey],
    ) -> Result<HashMap<UserKey, domain::identity::User>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let users = self.app.users_by_ids(&ids).await.map_err(Arc::new)?;
        Ok(users.into_iter().map(|u| (UserKey(u.id), u)).collect())
    }
}

/// All loaders for one request.
pub struct Loaders {
    pub catalog: DataLoader<CatalogLoader>,
    pub users: DataLoader<UserLoader>,
}

impl Loaders {
    pub fn new(app: App) -> Self {
        Self {
            catalog: DataLoader::new(CatalogLoader { app: app.clone() }, tokio::spawn),
            users: DataLoader::new(UserLoader { app }, tokio::spawn),
        }
    }
}
