//! Fills in a new work from a public catalog. Nothing is saved here: the
//! panel shows what came and the person creates the work.

use std::{collections::HashMap, sync::Arc};

use domain::{
    catalog::TaxonomyKind,
    source::{is_external_id, person_key, SourceHit, SourceWork, WorkSource},
    validation::slugify,
    Permission,
};
pub use infrastructure::sources::SourceCover;
use infrastructure::{
    repos::{self, sources::Lookalike},
    sources::{Found, SourceError},
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    rate_limit::{policy, Limit},
    Actor, App, AppError, AppResult,
};

/// Why nothing came, in a way the panel can explain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceProblem {
    /// It doesn't answer now; another one may.
    Unavailable,
    /// Too many questions in a minute.
    Busy,
    NotFound,
    /// Sexual content with minors.
    Refused,
    /// The link is of a source that is off.
    TurnedOff,
}

#[derive(Debug, Clone, Default)]
pub struct SourceSearch {
    pub hits: Vec<SourceHit>,
    pub problem: Option<SourceProblem>,
}

/// A word or person of the source and who it is here, if anyone.
#[derive(Debug, Clone)]
pub struct Matched {
    pub name: String,
    pub id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct SourceProposal {
    pub source: WorkSource,
    pub work: Arc<SourceWork>,
    pub genres: Vec<Matched>,
    pub categories: Vec<Matched>,
    pub tags: Vec<Matched>,
    pub authors: Vec<Matched>,
    pub artists: Vec<Matched>,
    pub lookalikes: Vec<Lookalike>,
}

/// Bigger than this isn't a small cover.
const MAX_THUMB: usize = 1024 * 1024;

/// Less than what each one allows: AniList takes 30 a minute.
fn limit_of(source: WorkSource) -> Limit {
    match source {
        WorkSource::Anilist => Limit::per(25, 60),
        WorkSource::Mangaupdates => Limit::per(40, 60),
    }
}

impl App {
    /// Every source and whether it is on.
    pub async fn work_sources(&self, actor: &Actor) -> AppResult<Vec<(WorkSource, bool)>> {
        if actor.require(Permission::WorksManage).is_err() {
            actor.require(Permission::SourcesManage)?;
        }
        let on = repos::sources::enabled(&self.db).await?;
        Ok(WorkSource::ALL
            .iter()
            .map(|s| (*s, on.contains(s)))
            .collect())
    }

    pub async fn set_work_source(
        &self,
        actor: &Actor,
        source: WorkSource,
        enabled: bool,
    ) -> AppResult<()> {
        actor.require(Permission::SourcesManage)?;
        let mut tx = self.db.begin().await?;
        if repos::sources::set_enabled(&mut *tx, source, enabled).await? {
            audit::record(
                &mut *tx,
                actor,
                if enabled {
                    "source.enabled"
                } else {
                    "source.disabled"
                },
                "work_source",
                None,
                json!({ "source": source }),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn is_source_on(&self, source: WorkSource) -> AppResult<bool> {
        Ok(repos::sources::enabled(&self.db).await?.contains(&source))
    }

    /// Counts a question to the source; the limit is shared by everyone.
    fn ask(&self, actor: &Actor, source: WorkSource) -> AppResult<Result<(), SourceProblem>> {
        let user = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("source:user:{user}"), policy::SOURCES_PER_USER)?;
        Ok(self
            .rate_limiter
            .hit(&format!("source:{source}"), limit_of(source))
            .map_err(|_| SourceProblem::Busy))
    }

    /// By name, or by the link of the page in any source that is on.
    pub async fn search_work_source(
        &self,
        actor: &Actor,
        source: WorkSource,
        text: &str,
    ) -> AppResult<(WorkSource, SourceSearch)> {
        actor.require(Permission::WorksManage)?;
        let text = text.trim();
        if !(2..=300).contains(&text.chars().count()) {
            return Err(AppError::validation("text", "write 2 to 300 characters"));
        }
        let trouble = |p| SourceSearch {
            problem: Some(p),
            ..Default::default()
        };
        let link = WorkSource::from_link(text);
        let source = link.as_ref().map_or(source, |(s, _)| *s);
        if !self.is_source_on(source).await? {
            return Ok((source, trouble(SourceProblem::TurnedOff)));
        }
        if let Some((_, id)) = link {
            return Ok((
                source,
                match self.source_page(actor, source, &id).await? {
                    Ok(w) => SourceSearch {
                        hits: vec![SourceHit {
                            external_id: w.external_id.clone(),
                            title: w.title.clone(),
                            work_type: w.work_type,
                            release_year: w.release_year,
                            status: w.status,
                            thumb_url: w.cover_url.clone(),
                        }],
                        problem: None,
                    },
                    Err(p) => trouble(p),
                },
            ));
        }
        let key = (source, text.to_lowercase());
        if let Some(hits) = self.source_searches.get(key.clone()) {
            let hits = hits.as_ref().clone();
            return Ok((
                source,
                SourceSearch {
                    hits,
                    problem: None,
                },
            ));
        }
        if let Err(p) = self.ask(actor, source)? {
            return Ok((source, trouble(p)));
        }
        Ok((
            source,
            match self.sources.search(source, text).await {
                Ok(hits) => {
                    self.source_searches.put(key, hits.clone());
                    SourceSearch {
                        hits,
                        problem: None,
                    }
                }
                Err(e) => trouble(problem(source, e)),
            },
        ))
    }

    async fn source_page(
        &self,
        actor: &Actor,
        source: WorkSource,
        id: &str,
    ) -> AppResult<Result<Arc<SourceWork>, SourceProblem>> {
        if !is_external_id(id) {
            return Err(AppError::validation("externalId", "invalid id"));
        }
        let key = (source, id.to_string());
        if let Some(w) = self.source_works.get(key.clone()) {
            return Ok(Ok(w));
        }
        if let Err(p) = self.ask(actor, source)? {
            return Ok(Err(p));
        }
        Ok(match self.sources.find(source, id).await {
            Ok(Found::Work(w)) => Ok(self.source_works.put(key, *w)),
            Ok(Found::Nothing) => Err(SourceProblem::NotFound),
            Ok(Found::Refused) => Err(SourceProblem::Refused),
            Err(e) => Err(problem(source, e)),
        })
    }

    /// What the source says about a work, matched with what exists here.
    pub async fn source_work(
        &self,
        actor: &Actor,
        source: WorkSource,
        external_id: &str,
    ) -> AppResult<Result<SourceProposal, SourceProblem>> {
        actor.require(Permission::WorksManage)?;
        if !self.is_source_on(source).await? {
            return Ok(Err(SourceProblem::TurnedOff));
        }
        let work = match self.source_page(actor, source, external_id).await? {
            Ok(w) => w,
            Err(p) => return Ok(Err(p)),
        };

        let mut people: HashMap<String, Uuid> = HashMap::new();
        for (id, name, others) in repos::sources::creator_names(&self.db).await? {
            for n in others.iter().chain([&name]) {
                people.entry(person_key(n)).or_insert(id);
            }
        }
        let person = |names: &[String]| {
            names
                .iter()
                .map(|n| Matched {
                    name: n.clone(),
                    id: people.get(&person_key(n)).copied(),
                })
                .collect::<Vec<_>>()
        };
        let mut terms = HashMap::new();
        for kind in TaxonomyKind::ALL {
            let known = self.list_terms(actor, *kind, false).await?;
            let list = work.terms.iter().filter(|t| t.kind == *kind);
            let list = list.map(|t| {
                let slug = slugify(&t.name);
                let here = known
                    .iter()
                    .find(|k| k.name.to_lowercase() == t.name.to_lowercase())
                    .or_else(|| {
                        known.iter().find(|k| {
                            !slug.is_empty() && (k.slug == slug || slugify(&k.name) == slug)
                        })
                    });
                Matched {
                    name: here.map_or(&t.name, |k| &k.name).clone(),
                    id: here.map(|k| k.id),
                }
            });
            terms.insert(*kind, list.collect::<Vec<_>>());
        }
        let titles: Vec<String> = std::iter::once(&work.title)
            .chain(&work.alt_titles)
            .map(|t| t.to_lowercase())
            .collect();
        let lookalikes = repos::sources::lookalikes(&self.db, source, external_id, &titles).await?;
        let mut of = |k| terms.remove(&k).unwrap_or_default();
        Ok(Ok(SourceProposal {
            source,
            genres: of(TaxonomyKind::Genre),
            categories: of(TaxonomyKind::Category),
            tags: of(TaxonomyKind::Tag),
            authors: person(&work.authors),
            artists: person(&work.artists),
            lookalikes,
            work,
        }))
    }

    /// Batch loader: where the data of each work came from.
    pub async fn sources_of_works(
        &self,
        work_ids: &[Uuid],
    ) -> AppResult<HashMap<Uuid, Vec<(WorkSource, String)>>> {
        Ok(repos::sources::of_works(&self.db, work_ids).await?)
    }

    /// Says that a work here is that one there. Its data stays as it is.
    pub async fn link_work_source(
        &self,
        actor: &Actor,
        work_id: Uuid,
        source: WorkSource,
        external_id: &str,
    ) -> AppResult<Option<SourceProblem>> {
        actor.require(Permission::WorksManage)?;
        self.linkable_work(work_id).await?;
        if !self.is_source_on(source).await? {
            return Ok(Some(SourceProblem::TurnedOff));
        }
        if let Err(p) = self.source_page(actor, source, external_id).await? {
            return Ok(Some(p));
        }
        let mut tx = self.db.begin().await?;
        repos::sources::link(&mut *tx, work_id, source, external_id).await?;
        audit::record(
            &mut *tx,
            actor,
            "work.source_linked",
            "work",
            Some(work_id),
            json!({ "source": source, "external_id": external_id }),
        )
        .await?;
        tx.commit().await?;
        Ok(None)
    }

    pub async fn unlink_work_source(
        &self,
        actor: &Actor,
        work_id: Uuid,
        source: WorkSource,
    ) -> AppResult<()> {
        actor.require(Permission::WorksManage)?;
        self.linkable_work(work_id).await?;
        let mut tx = self.db.begin().await?;
        if repos::sources::unlink(&mut *tx, work_id, source).await? {
            audit::record(
                &mut *tx,
                actor,
                "work.source_unlinked",
                "work",
                Some(work_id),
                json!({ "source": source }),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn linkable_work(&self, id: Uuid) -> AppResult<()> {
        let work = repos::works::find_by_id(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        if work.deleted_at.is_some() {
            return Err(AppError::Conflict(
                "work is deleted; restore it first".into(),
            ));
        }
        Ok(())
    }

    /// The small cover of a search result. It comes from where the pictures
    /// are, which doesn't count as a question; without it the result stands.
    pub async fn source_thumbnail(
        &self,
        actor: &Actor,
        source: WorkSource,
        url: &str,
    ) -> AppResult<Arc<Option<SourceCover>>> {
        actor.require(Permission::WorksManage)?;
        if let Some(t) = self.source_thumbs.get(url.to_string()) {
            return Ok(t);
        }
        let thumb = match self.sources.cover(source, url).await {
            Ok(c) => Some(c).filter(|c| c.bytes.len() <= MAX_THUMB),
            Err(e) => {
                problem(source, e);
                None
            }
        };
        Ok(self.source_thumbs.put(url.to_string(), thumb))
    }

    /// The cover, for the person to look at. It is only kept if they send it
    /// with the work, as any other picture. The address is never theirs.
    pub async fn source_cover(
        &self,
        actor: &Actor,
        source: WorkSource,
        external_id: &str,
    ) -> AppResult<Option<SourceCover>> {
        actor.require(Permission::WorksManage)?;
        actor.require(Permission::MediaUpload)?;
        if !self.is_source_on(source).await? {
            return Ok(None);
        }
        let Ok(work) = self.source_page(actor, source, external_id).await? else {
            return Ok(None);
        };
        let Some(url) = &work.cover_url else {
            return Ok(None);
        };
        if self.ask(actor, source)?.is_err() {
            return Ok(None);
        }
        match self.sources.cover(source, url).await {
            Ok(c) if c.bytes.len() <= self.settings.media_max_file_bytes => Ok(Some(c)),
            Ok(_) => Ok(None),
            Err(e) => {
                problem(source, e);
                Ok(None)
            }
        }
    }
}

fn problem(source: WorkSource, e: SourceError) -> SourceProblem {
    match e {
        SourceError::Busy => SourceProblem::Busy,
        SourceError::Failed(error) => {
            tracing::warn!(%source, %error, "work source failed");
            SourceProblem::Unavailable
        }
    }
}
