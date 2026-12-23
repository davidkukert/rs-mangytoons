use application::sources::{Matched, SourceCover, SourceProposal};
use async_graphql::{ComplexObject, Context, Enum, InputObject, SimpleObject, ID};
use base64::{engine::general_purpose::STANDARD, Engine};
use domain::source::SourceHit;

use super::enums::{ContentRating, ReadingDirection, WorkStatus, WorkType};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::id_of,
};

/// A public catalog the data of a work can come from.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::source::WorkSource")]
pub enum WorkSource {
    Anilist,
    Mangaupdates,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "application::sources::SourceProblem")]
pub enum SourceProblem {
    /// It doesn't answer now; another source may.
    Unavailable,
    /// Too many questions in a minute.
    Busy,
    NotFound,
    /// Sexual content with minors is never imported.
    Refused,
    TurnedOff,
}

#[derive(SimpleObject)]
pub struct WorkSourceSetting {
    pub source: WorkSource,
    pub enabled: bool,
}

/// Where the data of a work came from.
#[derive(InputObject)]
pub struct WorkSourceInput {
    pub source: WorkSource,
    #[graphql(validator(max_length = 18))]
    pub external_id: String,
}

/// Page of a work in a public catalog.
#[derive(SimpleObject)]
pub struct WorkSourceLink {
    pub source: WorkSource,
    pub external_id: String,
    pub url: String,
}

impl From<(domain::source::WorkSource, String)> for WorkSourceLink {
    fn from((source, external_id): (domain::source::WorkSource, String)) -> Self {
        Self {
            source: source.into(),
            url: source.page_url(&external_id),
            external_id,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "SourceHit", complex)]
pub struct SourceHitNode {
    pub external_id: String,
    pub title: String,
    #[graphql(name = "type")]
    pub work_type: WorkType,
    pub release_year: Option<i32>,
    pub status: Option<WorkStatus>,
    #[graphql(skip)]
    pub source: domain::source::WorkSource,
    #[graphql(skip)]
    pub thumb_url: Option<String>,
}

#[ComplexObject]
impl SourceHitNode {
    /// Small cover, only to recognize the work. Ask for it in a second
    /// search: it is slower, and the text is already remembered.
    #[graphql(complexity = "5 + child_complexity")]
    async fn thumbnail(&self, ctx: &Context<'_>) -> GqlResult<Option<SourceCoverImage>> {
        let Some(url) = &self.thumb_url else {
            return Ok(None);
        };
        let t = ctx
            .app()
            .source_thumbnail(ctx.actor(), self.source, url)
            .await
            .gql()?;
        Ok(t.as_ref().as_ref().map(Into::into))
    }
}

impl SourceHitNode {
    pub fn new(source: domain::source::WorkSource, h: SourceHit) -> Self {
        Self {
            external_id: h.external_id,
            title: h.title,
            work_type: h.work_type.into(),
            release_year: h.release_year,
            status: h.status.map(Into::into),
            source,
            thumb_url: h.thumb_url,
        }
    }
}

#[derive(SimpleObject)]
pub struct SourceSearchResult {
    /// The one asked, or the one of the link.
    pub source: WorkSource,
    pub hits: Vec<SourceHitNode>,
    pub problem: Option<SourceProblem>,
}

/// A name of the source; `id` when it exists here.
#[derive(SimpleObject)]
pub struct SourceMatch {
    pub name: String,
    pub id: Option<ID>,
}

impl From<Matched> for SourceMatch {
    fn from(m: Matched) -> Self {
        Self {
            name: m.name,
            id: m.id.map(id_of),
        }
    }
}

/// A work of this catalog that may be the same.
#[derive(SimpleObject)]
pub struct SourceLookalike {
    pub id: ID,
    pub title: String,
    /// It was imported from this very page.
    pub is_same: bool,
    pub is_deleted: bool,
}

#[derive(SimpleObject)]
#[graphql(name = "SourceWork")]
pub struct SourceWorkNode {
    pub external_id: String,
    /// Page of the work in the source.
    pub url: String,
    pub title: String,
    pub alt_titles: Vec<String>,
    pub synopsis: String,
    #[graphql(name = "type")]
    pub work_type: WorkType,
    pub status: Option<WorkStatus>,
    pub original_language: Option<String>,
    pub origin_country: Option<String>,
    pub release_year: Option<i32>,
    pub content_rating: ContentRating,
    pub reading_direction: ReadingDirection,
    pub genres: Vec<SourceMatch>,
    pub categories: Vec<SourceMatch>,
    pub tags: Vec<SourceMatch>,
    pub authors: Vec<SourceMatch>,
    pub artists: Vec<SourceMatch>,
    pub has_cover: bool,
    pub lookalikes: Vec<SourceLookalike>,
}

impl From<SourceProposal> for SourceWorkNode {
    fn from(p: SourceProposal) -> Self {
        let list = |v: Vec<Matched>| v.into_iter().map(Into::into).collect();
        let w = &*p.work;
        Self {
            external_id: w.external_id.clone(),
            url: p.source.page_url(&w.external_id),
            title: w.title.clone(),
            alt_titles: w.alt_titles.clone(),
            synopsis: w.synopsis.clone(),
            work_type: w.work_type.into(),
            status: w.status.map(Into::into),
            original_language: w.original_language.clone(),
            origin_country: w.origin_country.clone(),
            release_year: w.release_year,
            content_rating: w.content_rating.into(),
            reading_direction: w.reading_direction.into(),
            genres: list(p.genres),
            categories: list(p.categories),
            tags: list(p.tags),
            authors: list(p.authors),
            artists: list(p.artists),
            has_cover: w.cover_url.is_some(),
            lookalikes: p
                .lookalikes
                .into_iter()
                .map(|l| SourceLookalike {
                    id: id_of(l.id),
                    title: l.title,
                    is_same: l.is_same,
                    is_deleted: l.is_deleted,
                })
                .collect(),
        }
    }
}

#[derive(SimpleObject)]
pub struct SourceWorkResult {
    pub work: Option<SourceWorkNode>,
    pub problem: Option<SourceProblem>,
}

#[derive(SimpleObject)]
pub struct SourceCoverImage {
    pub content_type: String,
    pub base64: String,
}

impl From<&SourceCover> for SourceCoverImage {
    fn from(c: &SourceCover) -> Self {
        Self {
            content_type: c.content_type.into(),
            base64: STANDARD.encode(&c.bytes),
        }
    }
}
