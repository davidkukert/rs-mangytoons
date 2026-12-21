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

/// All loaders for one request.
pub struct Loaders {
    pub catalog: DataLoader<CatalogLoader>,
}

impl Loaders {
    pub fn new(app: App) -> Self {
        Self {
            catalog: DataLoader::new(CatalogLoader { app }, tokio::spawn),
        }
    }
}
