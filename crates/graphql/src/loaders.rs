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
        AppError::TwoFactorRequired => AppError::TwoFactorRequired,
        AppError::Forbidden => AppError::Forbidden,
        AppError::NotFound(w) => AppError::NotFound(w),
        AppError::Conflict(m) => AppError::Conflict(m.clone()),
        AppError::RateLimited { retry_after_secs } => AppError::RateLimited {
            retry_after_secs: *retry_after_secs,
        },
        AppError::UploadTooSlow => AppError::UploadTooSlow,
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

/// Next chapter to come out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NextReleaseKey(pub Uuid);

impl Loader<NextReleaseKey> for CatalogLoader {
    type Value = application::discovery::ScheduledChapter;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[NextReleaseKey],
    ) -> Result<HashMap<NextReleaseKey, Self::Value>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self.app.next_releases(&ids).await.map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|r| (NextReleaseKey(r.work.id), r))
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

/// Who is credited for a chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChapterGroupsKey(pub Uuid);

impl Loader<ChapterGroupsKey> for CatalogLoader {
    type Value = Vec<domain::group::ScanGroup>;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[ChapterGroupsKey],
    ) -> Result<HashMap<ChapterGroupsKey, Self::Value>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self.app.groups_of_chapters(&ids).await.map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|(id, list)| (ChapterGroupsKey(id), list))
            .collect())
    }
}

/// Who translated the public chapters of a work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkGroupsKey(pub Uuid);

impl Loader<WorkGroupsKey> for CatalogLoader {
    type Value = Vec<domain::group::ScanGroup>;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[WorkGroupsKey],
    ) -> Result<HashMap<WorkGroupsKey, Self::Value>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self.app.groups_of_works(&ids).await.map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|(id, list)| (WorkGroupsKey(id), list))
            .collect())
    }
}

/// What was said of a chapter a group sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChapterReviewKey(pub Uuid);

impl Loader<ChapterReviewKey> for CatalogLoader {
    type Value = domain::group::ChapterReview;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[ChapterReviewKey],
    ) -> Result<HashMap<ChapterReviewKey, Self::Value>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self.app.reviews_of_chapters(&ids).await.map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|r| (ChapterReviewKey(r.chapter_id), r))
            .collect())
    }
}

/// `(works, chapters)` readers see of a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroupTotalsKey(pub Uuid);

impl Loader<GroupTotalsKey> for CatalogLoader {
    type Value = (i64, i64);
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[GroupTotalsKey],
    ) -> Result<HashMap<GroupTotalsKey, (i64, i64)>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self.app.group_totals(&ids).await.map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|(id, t)| (GroupTotalsKey(id), t))
            .collect())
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
/// Work by id (visibility is checked by the caller).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkKey(pub Uuid);

impl Loader<WorkKey> for CatalogLoader {
    type Value = domain::catalog::Work;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[WorkKey],
    ) -> Result<HashMap<WorkKey, domain::catalog::Work>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let list = self.app.works_by_ids(&ids).await.map_err(Arc::new)?;
        Ok(list.into_iter().map(|w| (WorkKey(w.id), w)).collect())
    }
}

/// Number of users who favorited a work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FavoriteCountKey(pub Uuid);

impl Loader<FavoriteCountKey> for CatalogLoader {
    type Value = i64;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[FavoriteCountKey],
    ) -> Result<HashMap<FavoriteCountKey, i64>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self.app.favorite_counts(&ids).await.map_err(Arc::new)?;
        Ok(ids
            .into_iter()
            .map(|id| (FavoriteCountKey(id), found.get(&id).copied().unwrap_or(0)))
            .collect())
    }
}

/// Where the data of a work came from: source and id there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkSourcesKey(pub Uuid);

impl Loader<WorkSourcesKey> for CatalogLoader {
    type Value = Vec<(domain::source::WorkSource, String)>;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[WorkSourcesKey],
    ) -> Result<HashMap<WorkSourcesKey, Self::Value>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self.app.sources_of_works(&ids).await.map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|(id, list)| (WorkSourcesKey(id), list))
            .collect())
    }
}

/// Per-request loader of the signed-in user's own state (library, favorites,
/// progress, history). Bound to the actor's user id, so it can never return
/// another account's data.
pub struct ViewerLoader {
    app: App,
    user_id: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewerWorkKey(pub Uuid);

impl Loader<ViewerWorkKey> for ViewerLoader {
    type Value = application::library::ViewerWorkState;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[ViewerWorkKey],
    ) -> Result<HashMap<ViewerWorkKey, application::library::ViewerWorkState>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self
            .app
            .viewer_states(self.user_id, &ids)
            .await
            .map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|(k, v)| (ViewerWorkKey(k), v))
            .collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewerChapterKey(pub Uuid);

impl Loader<ViewerChapterKey> for ViewerLoader {
    type Value = domain::library::HistoryEntry;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[ViewerChapterKey],
    ) -> Result<HashMap<ViewerChapterKey, domain::library::HistoryEntry>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let list = self
            .app
            .history_for_chapters(self.user_id, &ids)
            .await
            .map_err(Arc::new)?;
        Ok(list
            .into_iter()
            .map(|h| (ViewerChapterKey(h.chapter_id), h))
            .collect())
    }
}

/// Paid chapters the viewer reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewerOpenKey(pub Uuid);

impl Loader<ViewerOpenKey> for ViewerLoader {
    type Value = ();
    type Error = LoadError;

    async fn load(&self, keys: &[ViewerOpenKey]) -> Result<HashMap<ViewerOpenKey, ()>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let open = self
            .app
            .paid_and_open(self.user_id, &ids)
            .await
            .map_err(Arc::new)?;
        Ok(open.into_iter().map(|id| (ViewerOpenKey(id), ())).collect())
    }
}

/// Coins to open a chapter of the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkCoinsKey(pub Uuid);

impl Loader<WorkCoinsKey> for CatalogLoader {
    type Value = i32;
    type Error = LoadError;

    async fn load(&self, keys: &[WorkCoinsKey]) -> Result<HashMap<WorkCoinsKey, i32>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let prices = self.app.coin_prices(&ids).await.map_err(Arc::new)?;
        Ok(prices
            .into_iter()
            .map(|(id, coins)| (WorkCoinsKey(id), coins))
            .collect())
    }
}

pub struct Loaders {
    pub catalog: DataLoader<CatalogLoader>,
    pub users: DataLoader<UserLoader>,
    /// Present only for authenticated requests.
    pub viewer: Option<DataLoader<ViewerLoader>>,
}

impl Loaders {
    pub fn new(app: App, user_id: Option<Uuid>) -> Self {
        Self {
            catalog: DataLoader::new(CatalogLoader { app: app.clone() }, tokio::spawn),
            users: DataLoader::new(UserLoader { app: app.clone() }, tokio::spawn),
            viewer: user_id
                .map(|user_id| DataLoader::new(ViewerLoader { app, user_id }, tokio::spawn)),
        }
    }
}

/// First works of a collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CollectionWorksKey {
    pub id: Uuid,
    pub include_hidden: bool,
    pub limit: i64,
}

impl Loader<CollectionWorksKey> for CatalogLoader {
    type Value = Vec<domain::catalog::Work>;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[CollectionWorksKey],
    ) -> Result<HashMap<CollectionWorksKey, Vec<domain::catalog::Work>>, LoadError> {
        // usually a single group: every collection of a query with the same arguments
        let mut groups: HashMap<(bool, i64), Vec<Uuid>> = HashMap::new();
        for k in keys {
            groups
                .entry((k.include_hidden, k.limit))
                .or_default()
                .push(k.id);
        }
        let mut out = HashMap::new();
        for ((include_hidden, limit), ids) in groups {
            let found = self
                .app
                .works_of_collections(&ids, include_hidden, limit)
                .await
                .map_err(Arc::new)?;
            out.extend(found.into_iter().map(|(id, works)| {
                let key = CollectionWorksKey {
                    id,
                    include_hidden,
                    limit,
                };
                (key, works)
            }));
        }
        Ok(out)
    }
}

/// Number of works of a collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CollectionCountKey {
    pub id: Uuid,
    pub include_hidden: bool,
}

impl Loader<CollectionCountKey> for CatalogLoader {
    type Value = i64;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[CollectionCountKey],
    ) -> Result<HashMap<CollectionCountKey, i64>, LoadError> {
        let mut out = HashMap::new();
        for include_hidden in [false, true] {
            let ids: Vec<Uuid> = keys
                .iter()
                .filter(|k| k.include_hidden == include_hidden)
                .map(|k| k.id)
                .collect();
            if ids.is_empty() {
                continue;
            }
            let found = self
                .app
                .collection_work_counts(&ids, include_hidden)
                .await
                .map_err(Arc::new)?;
            out.extend(
                found
                    .into_iter()
                    .map(|(id, n)| (CollectionCountKey { id, include_hidden }, n)),
            );
        }
        Ok(out)
    }
}

/// Readable works of a reader's list: how many and the first four. The caller
/// checks who may see the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListPreviewKey(pub Uuid);

impl Loader<ListPreviewKey> for CatalogLoader {
    type Value = (i64, Vec<domain::catalog::Work>);
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[ListPreviewKey],
    ) -> Result<HashMap<ListPreviewKey, (i64, Vec<domain::catalog::Work>)>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let found = self.app.list_previews(&ids, 4).await.map_err(Arc::new)?;
        Ok(found
            .into_iter()
            .map(|(id, v)| (ListPreviewKey(id), v))
            .collect())
    }
}

/// A reader's list by id; the caller checks who may see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListKey(pub Uuid);

impl Loader<ListKey> for CatalogLoader {
    type Value = domain::reading_list::ReadingList;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[ListKey],
    ) -> Result<HashMap<ListKey, domain::reading_list::ReadingList>, LoadError> {
        let ids: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let list = self.app.lists_by_ids(&ids).await.map_err(Arc::new)?;
        Ok(list.into_iter().map(|l| (ListKey(l.id), l)).collect())
    }
}

/// Public page of an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpenProfileKey(pub Uuid);

impl Loader<OpenProfileKey> for CatalogLoader {
    type Value = Uuid;
    type Error = LoadError;

    async fn load(
        &self,
        keys: &[OpenProfileKey],
    ) -> Result<HashMap<OpenProfileKey, Uuid>, LoadError> {
        let users: Vec<Uuid> = keys.iter().map(|k| k.0).collect();
        let open = self.app.open_profiles(&users).await.map_err(Arc::new)?;
        Ok(open
            .into_iter()
            .map(|(user, id)| (OpenProfileKey(user), id))
            .collect())
    }
}
