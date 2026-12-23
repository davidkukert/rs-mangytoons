//! Reads works from public catalogs. Only what the staff asks for, one work at
//! a time: copying a whole catalog is against the terms of all of them.

use std::time::Duration;

use domain::{
    catalog::{ContentRating, ReadingDirection, TaxonomyKind, WorkStatus, WorkType},
    source::{SourceHit, SourceTerm, SourceWork, WorkSource},
};
use reqwest::{header, StatusCode, Url};
use serde::Deserialize;
use serde_json::json;

const ANILIST: &str = "https://graphql.anilist.co";
const MANGAUPDATES: &str = "https://api.mangaupdates.com/v1";
const MAX_JSON: usize = 4 * 1024 * 1024;
const MAX_COVER: usize = 10 * 1024 * 1024;
const MAX_HITS: usize = 10;
const MAX_TAGS: usize = 10;

#[derive(Debug, PartialEq, Eq)]
pub enum SourceError {
    /// They ask to slow down.
    Busy,
    /// Out of the air, or answering something else.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceCover {
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    Work(Box<SourceWork>),
    Nothing,
    /// Sexual content with minors never comes in.
    Refused,
}

#[async_trait::async_trait]
pub trait WorkSources: Send + Sync {
    async fn search(&self, source: WorkSource, text: &str) -> Result<Vec<SourceHit>, SourceError>;
    async fn find(&self, source: WorkSource, id: &str) -> Result<Found, SourceError>;
    /// `url` is [`SourceWork::cover_url`] or [`SourceHit::thumb_url`].
    async fn cover(&self, source: WorkSource, url: &str) -> Result<SourceCover, SourceError>;
}

/// The real ones.
pub struct PublicSources {
    http: reqwest::Client,
}

impl PublicSources {
    pub fn new() -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            .https_only(true)
            .user_agent("manga-catalog/1.0")
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { http })
    }

    async fn post<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<Option<T>, SourceError> {
        let req = self
            .http
            .post(url)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.to_string());
        self.json(req).await
    }

    async fn json<T: serde::de::DeserializeOwned>(
        &self,
        req: reqwest::RequestBuilder,
    ) -> Result<Option<T>, SourceError> {
        let res = req
            .header(header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(failed)?;
        match res.status() {
            StatusCode::NOT_FOUND => return Ok(None),
            StatusCode::TOO_MANY_REQUESTS => return Err(SourceError::Busy),
            s if !s.is_success() => return Err(SourceError::Failed(s.to_string())),
            _ => {}
        }
        let body = limited(res, MAX_JSON).await?;
        serde_json::from_slice(&body)
            .map(Some)
            .map_err(|e| SourceError::Failed(e.to_string()))
    }
}

fn failed(e: reqwest::Error) -> SourceError {
    SourceError::Failed(e.without_url().to_string())
}

/// The body, giving up as soon as it is bigger than it should.
async fn limited(mut res: reqwest::Response, max: usize) -> Result<Vec<u8>, SourceError> {
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(failed)? {
        if body.len() + chunk.len() > max {
            return Err(SourceError::Failed("answer too big".into()));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn cover_url(source: WorkSource, url: &str) -> Option<Url> {
    let url = Url::parse(url).ok()?;
    let ours = url.scheme() == "https"
        && url.host_str() == Some(source.cover_host())
        && url.port().is_none()
        && url.username().is_empty();
    ours.then_some(url)
}

const HIT: &str = "id title{romaji english native} format status(version:2) countryOfOrigin startDate{year} isAdult coverImage{medium} tags{name rank isGeneralSpoiler isMediaSpoiler}";
const FULL: &str = "synonyms genres description(asHtml:false) coverImage{extraLarge large} staff(perPage:15,sort:RELEVANCE){edges{role node{name{full}}}}";

#[async_trait::async_trait]
impl WorkSources for PublicSources {
    async fn search(&self, source: WorkSource, text: &str) -> Result<Vec<SourceHit>, SourceError> {
        match source {
            WorkSource::Anilist => {
                let query = format!("query($s:String){{Page(perPage:20){{media(search:$s,type:MANGA,sort:SEARCH_MATCH){{{HIT}}}}}}}");
                let body = json!({ "query": query, "variables": { "s": text } });
                let r: Option<AlAnswer> = self.post(ANILIST, &body).await?;
                let list = r
                    .and_then(|r| r.data.page)
                    .map(|p| p.media)
                    .unwrap_or_default();
                Ok(list
                    .iter()
                    .filter_map(AlMedia::hit)
                    .take(MAX_HITS)
                    .collect())
            }
            WorkSource::Mangaupdates => {
                let body = json!({ "search": text, "perpage": 25 });
                let url = format!("{MANGAUPDATES}/series/search");
                let r: Option<MuSearch> = self.post(&url, &body).await?;
                let list = r.map(|r| r.results).unwrap_or_default();
                Ok(list
                    .iter()
                    .filter_map(|r| r.record.hit())
                    .take(MAX_HITS)
                    .collect())
            }
        }
    }

    async fn find(&self, source: WorkSource, id: &str) -> Result<Found, SourceError> {
        let id: u64 = id
            .parse()
            .map_err(|_| SourceError::Failed("bad id".into()))?;
        match source {
            // their numbers have 32 bits
            WorkSource::Anilist if i32::try_from(id).is_err() => Ok(Found::Nothing),
            WorkSource::Anilist => {
                let query = format!("query($i:Int){{Media(id:$i,type:MANGA){{{HIT} {FULL}}}}}");
                let body = json!({ "query": query, "variables": { "i": id } });
                let r: Option<AlAnswer> = self.post(ANILIST, &body).await?;
                Ok(r.and_then(|r| r.data.media)
                    .map_or(Found::Nothing, |m| m.work()))
            }
            WorkSource::Mangaupdates => {
                let url = format!("{MANGAUPDATES}/series/{id}");
                let r: Option<MuSeries> = self.json(self.http.get(url)).await?;
                Ok(r.map_or(Found::Nothing, |s| s.work()))
            }
        }
    }

    async fn cover(&self, source: WorkSource, url: &str) -> Result<SourceCover, SourceError> {
        let url =
            cover_url(source, url).ok_or_else(|| SourceError::Failed("odd address".into()))?;
        let res = self.http.get(url).send().await.map_err(failed)?;
        match res.status() {
            StatusCode::TOO_MANY_REQUESTS => return Err(SourceError::Busy),
            s if !s.is_success() => return Err(SourceError::Failed(s.to_string())),
            _ => {}
        }
        let bytes = limited(res, MAX_COVER).await?;
        image_type(&bytes)
            .map(|content_type| SourceCover {
                content_type,
                bytes,
            })
            .ok_or_else(|| SourceError::Failed("not an image".into()))
    }
}

/// By the first bytes, whatever the server says.
fn image_type(b: &[u8]) -> Option<&'static str> {
    match b {
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

// ----- AniList -----------------------------------------------------------------

#[derive(Deserialize)]
struct AlAnswer {
    data: AlData,
}
#[derive(Deserialize)]
struct AlData {
    #[serde(rename = "Page")]
    page: Option<AlPage>,
    #[serde(rename = "Media")]
    media: Option<AlMedia>,
}
#[derive(Deserialize)]
struct AlPage {
    media: Vec<AlMedia>,
}
#[derive(Deserialize)]
struct AlTitle {
    romaji: Option<String>,
    english: Option<String>,
    native: Option<String>,
}
#[derive(Deserialize)]
struct AlDate {
    year: Option<i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AlTag {
    name: String,
    rank: Option<i32>,
    #[serde(default)]
    is_general_spoiler: bool,
    #[serde(default)]
    is_media_spoiler: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AlCover {
    medium: Option<String>,
    extra_large: Option<String>,
    large: Option<String>,
}
#[derive(Deserialize)]
struct AlStaff {
    edges: Vec<AlEdge>,
}
#[derive(Deserialize)]
struct AlEdge {
    role: Option<String>,
    node: AlPerson,
}
#[derive(Deserialize)]
struct AlPerson {
    name: AlName,
}
#[derive(Deserialize)]
struct AlName {
    full: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AlMedia {
    id: u64,
    title: AlTitle,
    format: Option<String>,
    status: Option<String>,
    country_of_origin: Option<String>,
    start_date: Option<AlDate>,
    is_adult: Option<bool>,
    #[serde(default)]
    tags: Vec<AlTag>,
    #[serde(default)]
    synonyms: Vec<String>,
    #[serde(default)]
    genres: Vec<String>,
    description: Option<String>,
    cover_image: Option<AlCover>,
    staff: Option<AlStaff>,
}

impl AlMedia {
    fn has_tag(&self, name: &str) -> bool {
        self.tags.iter().any(|t| t.name.eq_ignore_ascii_case(name))
    }

    fn refused(&self) -> bool {
        self.is_adult == Some(true) && (self.has_tag("Loli") || self.has_tag("Shota"))
    }

    /// Prose isn't read here.
    fn is_comic(&self) -> bool {
        self.format.as_deref() != Some("NOVEL")
    }

    fn title(&self) -> Option<&str> {
        let t = &self.title;
        [&t.english, &t.romaji, &t.native]
            .into_iter()
            .find_map(|s| s.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    }

    fn kind(&self) -> WorkType {
        match self.country_of_origin.as_deref() {
            Some("JP") => WorkType::Manga,
            Some("KR") => WorkType::Manhwa,
            Some("CN" | "TW" | "HK") => WorkType::Manhua,
            _ => WorkType::Other,
        }
    }

    fn state(&self) -> Option<WorkStatus> {
        match self.status.as_deref()? {
            "RELEASING" => Some(WorkStatus::Ongoing),
            "FINISHED" => Some(WorkStatus::Completed),
            "HIATUS" => Some(WorkStatus::Hiatus),
            "CANCELLED" => Some(WorkStatus::Cancelled),
            "NOT_YET_RELEASED" => Some(WorkStatus::Upcoming),
            _ => None,
        }
    }

    fn hit(&self) -> Option<SourceHit> {
        if !self.is_comic() || self.refused() {
            return None;
        }
        Some(SourceHit {
            external_id: self.id.to_string(),
            title: self.title()?.to_string(),
            work_type: self.kind(),
            release_year: self.start_date.as_ref().and_then(|d| d.year),
            status: self.state(),
            thumb_url: self.cover_image.as_ref().and_then(|c| c.medium.clone()),
        })
    }

    fn work(self) -> Found {
        if self.refused() {
            return Found::Refused;
        }
        let Some(hit) = self.hit() else {
            return Found::Nothing;
        };
        let names = [&self.title.english, &self.title.romaji, &self.title.native];
        let alt: Vec<String> = names
            .into_iter()
            .flatten()
            .chain(&self.synonyms)
            .cloned()
            .collect();
        let mut words: Vec<SourceTerm> = self
            .genres
            .iter()
            .filter(|g| *g != "Hentai")
            .map(|g| SourceTerm::translate(g, TaxonomyKind::Genre))
            .collect();
        let mut tags: Vec<&AlTag> = self
            .tags
            .iter()
            .filter(|t| !t.is_general_spoiler && !t.is_media_spoiler && t.rank.unwrap_or(0) >= 60)
            .collect();
        tags.sort_by_key(|t| -t.rank.unwrap_or(0));
        words.extend(
            tags.iter()
                .take(MAX_TAGS)
                .map(|t| SourceTerm::translate(&t.name, TaxonomyKind::Tag)),
        );
        let (mut authors, mut artists) = (Vec::new(), Vec::new());
        for e in self.staff.map(|s| s.edges).unwrap_or_default() {
            let Some(name) = e.node.name.full else {
                continue;
            };
            // "Story & Art", "Original Story", "Art"; not "Art Assistant" or "Translator"
            let role = e.role.unwrap_or_default().to_lowercase();
            let role = role.split(" (").next().unwrap_or_default();
            let both = role == "story & art";
            if both || matches!(role, "story" | "original story" | "original creator") {
                authors.push(name.clone());
            }
            if both || matches!(role, "art" | "illustration") {
                artists.push(name);
            }
        }
        // "adult" there is only about sex; the tags tell about the rest
        let strong = |names: &[&str]| {
            self.tags
                .iter()
                .any(|t| t.rank.unwrap_or(0) >= 50 && names.contains(&t.name.as_str()))
        };
        let rating = if self.is_adult == Some(true) || strong(&["Gore", "Rape", "Torture"]) {
            ContentRating::Mature
        } else if self.genres.iter().any(|g| g == "Ecchi") || strong(&["Nudity"]) {
            ContentRating::Suggestive
        } else {
            ContentRating::Safe
        };
        let scrolls = self.tags.iter().any(|t| t.name == "Long Strip");
        let language = self.country_of_origin.as_deref().and_then(|c| match c {
            "JP" => Some("ja"),
            "KR" => Some("ko"),
            "CN" | "TW" | "HK" => Some("zh"),
            _ => None,
        });
        finish(Draft {
            hit,
            alt,
            synopsis: self.description.unwrap_or_default(),
            language,
            country: self.country_of_origin,
            rating,
            scrolls,
            words,
            authors,
            artists,
            cover_url: self.cover_image.and_then(|c| c.extra_large.or(c.large)),
        })
    }
}

// ----- MangaUpdates ------------------------------------------------------------

#[derive(Deserialize)]
struct MuSearch {
    results: Vec<MuResult>,
}
#[derive(Deserialize)]
struct MuResult {
    record: MuSeries,
}
#[derive(Deserialize)]
struct MuGenre {
    genre: String,
}
#[derive(Deserialize)]
struct MuCategory {
    category: String,
    #[serde(default)]
    votes: i64,
}
#[derive(Deserialize)]
struct MuTitle {
    title: String,
}
#[derive(Deserialize)]
struct MuAuthor {
    name: String,
    #[serde(rename = "type")]
    role: Option<String>,
}
#[derive(Deserialize)]
struct MuImage {
    url: Option<MuImageUrl>,
}
#[derive(Deserialize)]
struct MuImageUrl {
    original: Option<String>,
    thumb: Option<String>,
}
/// Lists come as `null` when they are empty.
#[derive(Deserialize)]
struct MuSeries {
    series_id: u64,
    title: String,
    description: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    year: Option<String>,
    status: Option<String>,
    completed: Option<bool>,
    genres: Option<Vec<MuGenre>>,
    categories: Option<Vec<MuCategory>>,
    associated: Option<Vec<MuTitle>>,
    authors: Option<Vec<MuAuthor>>,
    image: Option<MuImage>,
}

impl MuSeries {
    fn is(&self, genre: &str) -> bool {
        self.genres.iter().flatten().any(|g| g.genre == genre)
    }

    fn refused(&self) -> bool {
        self.is("Lolicon") || self.is("Shotacon")
    }

    fn kind(&self) -> Option<WorkType> {
        match self.kind.as_deref().unwrap_or_default() {
            "Manga" | "Doujinshi" => Some(WorkType::Manga),
            "Manhwa" => Some(WorkType::Manhwa),
            "Manhua" => Some(WorkType::Manhua),
            "OEL" => Some(WorkType::Comic),
            "Novel" | "Artbook" | "Drama CD" => None,
            _ => Some(WorkType::Other),
        }
    }

    /// The search doesn't tell it; the page does, e.g. `"43 Volumes (Ongoing)"`.
    fn state(&self) -> Option<WorkStatus> {
        let text = self.status.as_deref()?.to_lowercase();
        let first = text.lines().next().unwrap_or_default();
        if first.contains("hiatus") {
            Some(WorkStatus::Hiatus)
        } else if first.contains("discontinued") || first.contains("cancelled") {
            Some(WorkStatus::Cancelled)
        } else if first.contains("ongoing") {
            Some(WorkStatus::Ongoing)
        } else if self.completed == Some(true) || first.contains("complete") {
            Some(WorkStatus::Completed)
        } else {
            None
        }
    }

    fn hit(&self) -> Option<SourceHit> {
        if self.refused() {
            return None;
        }
        let year = self.year.as_deref().unwrap_or_default();
        Some(SourceHit {
            external_id: self.series_id.to_string(),
            title: clean(&self.title),
            work_type: self.kind()?,
            // "2005" or "2005-2007"
            release_year: year.get(..4).and_then(|y| y.parse().ok()),
            status: self.state(),
            thumb_url: self
                .image
                .as_ref()
                .and_then(|i| i.url.as_ref())
                .and_then(|u| u.thumb.clone()),
        })
    }

    fn work(self) -> Found {
        if self.refused() {
            return Found::Refused;
        }
        let Some(hit) = self.hit() else {
            return Found::Nothing;
        };
        let rating = if ["Adult", "Hentai", "Smut", "Mature"]
            .iter()
            .any(|g| self.is(g))
        {
            ContentRating::Mature
        } else if self.is("Ecchi") {
            ContentRating::Suggestive
        } else {
            ContentRating::Safe
        };
        let mut words: Vec<SourceTerm> = self
            .genres
            .iter()
            .flatten()
            .map(|g| g.genre.as_str())
            .filter(|g| !["Adult", "Hentai", "Smut", "Mature", "Doujinshi"].contains(g))
            .map(|g| SourceTerm::translate(g, TaxonomyKind::Genre))
            .collect();
        let mut tags = self.categories.unwrap_or_default();
        tags.sort_by_key(|c| -c.votes);
        words.extend(
            tags.iter()
                .filter(|c| c.votes > 0)
                .take(MAX_TAGS)
                // "Male Protagonist/s"
                .map(|c| {
                    SourceTerm::translate(c.category.trim_end_matches("/s"), TaxonomyKind::Tag)
                }),
        );
        let (mut authors, mut artists) = (Vec::new(), Vec::new());
        for a in self.authors.unwrap_or_default() {
            let name = natural_name(&a.name);
            match a.role.as_deref() {
                Some("Artist") => artists.push(name),
                _ => authors.push(name),
            }
        }
        let (language, country) = match hit.work_type {
            WorkType::Manga => (Some("ja"), Some("JP")),
            WorkType::Manhwa => (Some("ko"), Some("KR")),
            WorkType::Manhua => (Some("zh"), Some("CN")),
            WorkType::Comic => (Some("en"), None),
            _ => (None, None),
        };
        finish(Draft {
            hit,
            alt: self
                .associated
                .into_iter()
                .flatten()
                .map(|t| t.title)
                .collect(),
            synopsis: self.description.unwrap_or_default(),
            language,
            country: country.map(Into::into),
            rating,
            scrolls: false,
            words,
            authors,
            artists,
            cover_url: self.image.and_then(|i| i.url).and_then(|u| u.original),
        })
    }
}

/// `"MIURA Kentaro"` is `"Kentaro Miura"`.
fn natural_name(name: &str) -> String {
    let name = clean(name);
    let parts: Vec<&str> = name.split_whitespace().collect();
    let shouted = |s: &str| s.chars().count() > 1 && s == s.to_uppercase() && s != s.to_lowercase();
    let last = parts.iter().take_while(|p| shouted(p)).count();
    if last == 0 || last == parts.len() {
        return name;
    }
    let family = parts[..last].iter().map(|p| {
        let mut c = p.chars();
        let first = c.next().unwrap_or_default();
        format!("{first}{}", c.as_str().to_lowercase())
    });
    let given = parts[last..].iter().map(|p| (*p).to_string());
    given.chain(family).collect::<Vec<_>>().join(" ")
}

// ----- both --------------------------------------------------------------------

struct Draft {
    hit: SourceHit,
    alt: Vec<String>,
    synopsis: String,
    language: Option<&'static str>,
    country: Option<String>,
    rating: ContentRating,
    scrolls: bool,
    words: Vec<SourceTerm>,
    authors: Vec<String>,
    artists: Vec<String>,
    cover_url: Option<String>,
}

fn finish(d: Draft) -> Found {
    let hit = d.hit;
    let title = cut(&hit.title, 300);
    let alt = d.alt.iter().map(|s| clean(s)).filter(|s| *s != title);
    let mut terms: Vec<SourceTerm> = Vec::new();
    for t in d.words {
        let t = SourceTerm {
            name: cut(&clean(&t.name), 80),
            ..t
        };
        if !t.name.is_empty() && !terms.contains(&t) {
            terms.push(t);
        }
    }
    let people = |list: Vec<String>| {
        domain::validation::clean_list(&list.iter().map(|s| clean(s)).collect::<Vec<_>>(), 10, 200)
    };
    Found::Work(Box::new(SourceWork {
        external_id: hit.external_id,
        alt_titles: domain::validation::clean_list(&alt.collect::<Vec<_>>(), 20, 300),
        title,
        synopsis: cut(&plain(&d.synopsis), 10_000),
        work_type: hit.work_type,
        status: hit.status,
        original_language: d.language.map(Into::into),
        origin_country: d.country.filter(|c| c.len() == 2),
        release_year: hit.release_year,
        content_rating: d.rating,
        reading_direction: match hit.work_type {
            _ if d.scrolls => ReadingDirection::Vertical,
            WorkType::Manga => ReadingDirection::Rtl,
            WorkType::Manhwa | WorkType::Webtoon => ReadingDirection::Vertical,
            _ => ReadingDirection::Ltr,
        },
        terms,
        authors: people(d.authors),
        artists: people(d.artists),
        cover_url: d.cover_url,
    }))
}

fn cut(s: &str, max: usize) -> String {
    s.chars().take(max).collect::<String>().trim().to_string()
}

/// One line without entities (`&#039;`, `&amp;`).
fn clean(s: &str) -> String {
    entities(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = rest.find(';').filter(|end| *end <= 8).and_then(|end| {
            let c = match &rest[1..end] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => {
                    let n = n.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code).filter(|c| !c.is_control())?
                }
            };
            Some((c, end))
        });
        match known {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A synopsis without HTML, Markdown and spoilers (`~!…!~`).
fn plain(s: &str) -> String {
    let mut text = s.replace("\r\n", "\n");
    while let Some(start) = text.find("~!") {
        let end = text[start..]
            .find("!~")
            .map_or(text.len(), |e| start + e + 2);
        text.replace_range(start..end, "");
    }
    // tags; a "<" that opens nothing stays
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let opens = rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        match rest.find('>').filter(|_| opens) {
            Some(end) => {
                if rest[1..end].to_ascii_lowercase().starts_with("br") {
                    out.push('\n');
                }
                rest = &rest[end + 1..];
            }
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    // [text](address) is just the text
    while let Some(mid) = out.find("](") {
        let (Some(open), Some(close)) = (out[..mid].rfind('['), out[mid..].find(')')) else {
            break;
        };
        let label = out[open + 1..mid].to_string();
        out.replace_range(open..mid + close + 1, &label);
    }
    let out = entities(&out.replace(['*', '_'], ""));
    let mut lines: Vec<&str> = Vec::new();
    for line in out.lines().map(str::trim) {
        if !(line.is_empty() && lines.last().is_none_or(|l| l.is_empty())) {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_string()
}

// ----- development -------------------------------------------------------------

/// Made-up works, the same in every source, for development and tests.
/// Searching for "fora do ar" pretends the source is down.
pub struct PretendSources;

impl PretendSources {
    fn works() -> Vec<SourceWork> {
        let term = SourceTerm::translate;
        let base = SourceWork {
            external_id: "101".into(),
            title: "The Lighthouse Courier".into(),
            alt_titles: vec!["Toudai no Haitatsunin".into(), "灯台の配達人".into()],
            synopsis:
                "A young courier carries letters between lighthouses.\n\nOne of them has no sender."
                    .into(),
            work_type: WorkType::Manga,
            status: Some(WorkStatus::Ongoing),
            original_language: Some("ja".into()),
            origin_country: Some("JP".into()),
            release_year: Some(2021),
            content_rating: ContentRating::Safe,
            reading_direction: ReadingDirection::Rtl,
            terms: vec![
                term("Fantasy", TaxonomyKind::Genre),
                term("Mystery", TaxonomyKind::Genre),
                term("Seinen", TaxonomyKind::Genre),
                term("Magic", TaxonomyKind::Tag),
                term("Lighthouses", TaxonomyKind::Tag),
            ],
            authors: vec!["Tanabe Aiko".into()],
            artists: vec!["Nao Fictional".into()],
            cover_url: Some("cover".into()),
        };
        vec![
            SourceWork {
                external_id: "102".into(),
                title: "Night Market Oath".into(),
                alt_titles: vec![],
                work_type: WorkType::Manhwa,
                status: Some(WorkStatus::Completed),
                original_language: Some("ko".into()),
                origin_country: Some("KR".into()),
                content_rating: ContentRating::Mature,
                reading_direction: ReadingDirection::Vertical,
                cover_url: None,
                ..base.clone()
            },
            base,
        ]
    }
}

#[async_trait::async_trait]
impl WorkSources for PretendSources {
    async fn search(&self, _: WorkSource, text: &str) -> Result<Vec<SourceHit>, SourceError> {
        let text = text.to_lowercase();
        if text == "fora do ar" {
            return Err(SourceError::Failed("pretending".into()));
        }
        Ok(Self::works()
            .into_iter()
            .filter(|w| w.title.to_lowercase().contains(&text))
            .map(|w| SourceHit {
                external_id: w.external_id,
                title: w.title,
                work_type: w.work_type,
                release_year: w.release_year,
                status: w.status,
                thumb_url: w.cover_url,
            })
            .collect())
    }

    async fn find(&self, _: WorkSource, id: &str) -> Result<Found, SourceError> {
        let found = Self::works().into_iter().find(|w| w.external_id == id);
        Ok(found.map_or(Found::Nothing, |w| Found::Work(Box::new(w))))
    }

    async fn cover(&self, _: WorkSource, _: &str) -> Result<SourceCover, SourceError> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_fn(200, 300, |_, y| image::Rgb([40, 70, (y / 2) as u8 + 60]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .map_err(|e| SourceError::Failed(e.to_string()))?;
        Ok(SourceCover {
            content_type: "image/png",
            bytes: bytes.into_inner(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(f: Found) -> SourceWork {
        match f {
            Found::Work(w) => *w,
            other => panic!("expected a work, got {other:?}"),
        }
    }
    fn names(w: &SourceWork, kind: TaxonomyKind) -> Vec<&str> {
        let of = w.terms.iter().filter(|t| t.kind == kind);
        of.map(|t| t.name.as_str()).collect()
    }

    fn anilist() -> serde_json::Value {
        json!({ "data": { "Media": {
            "id": 7, "title": { "romaji": "Kasou no Umi", "english": "Made-up Sea", "native": "架空の海" },
            "synonyms": ["Kasou no Umi", "Sea &amp; Sky"], "format": "MANGA", "status": "HIATUS",
            "countryOfOrigin": "KR", "startDate": { "year": 2018 }, "isAdult": false,
            "genres": ["Action", "Ecchi"],
            "tags": [
                { "name": "Kaiju", "rank": 61, "isGeneralSpoiler": false, "isMediaSpoiler": false },
                { "name": "Magic", "rank": 90, "isGeneralSpoiler": false, "isMediaSpoiler": false },
                { "name": "Revenge", "rank": 99, "isGeneralSpoiler": false, "isMediaSpoiler": true },
                { "name": "Samurai", "rank": 20, "isGeneralSpoiler": false, "isMediaSpoiler": false }
            ],
            "description": "First &amp; <i>best</i>.<br><br>\n~!The end!~Second line",
            "coverImage": { "medium": "https://s4.anilist.co/s.jpg", "extraLarge": "https://s4.anilist.co/x.jpg", "large": null },
            "staff": { "edges": [
                { "role": "Story", "node": { "name": { "full": "Ana One" } } },
                { "role": "Art (vol 1)", "node": { "name": { "full": "Bia Two" } } },
                { "role": "Translator (English)", "node": { "name": { "full": "Not Me" } } }
            ] }
        } } })
    }

    #[test]
    fn reads_anilist() {
        let a: AlAnswer = serde_json::from_value(anilist()).unwrap();
        let m = a.data.media.unwrap();
        assert_eq!(
            m.hit().unwrap().thumb_url.as_deref(),
            Some("https://s4.anilist.co/s.jpg")
        );
        let w = work(m.work());
        assert_eq!(w.cover_url.as_deref(), Some("https://s4.anilist.co/x.jpg"));
        assert_eq!(w.title, "Made-up Sea");
        assert_eq!(w.alt_titles, ["Kasou no Umi", "架空の海", "Sea & Sky"]);
        assert_eq!(w.synopsis, "First & best.\n\nSecond line");
        assert_eq!(
            (w.work_type, w.status),
            (WorkType::Manhwa, Some(WorkStatus::Hiatus))
        );
        assert_eq!(w.original_language.as_deref(), Some("ko"));
        assert_eq!(w.content_rating, ContentRating::Suggestive);
        assert_eq!(w.reading_direction, ReadingDirection::Vertical);
        assert_eq!(names(&w, TaxonomyKind::Genre), ["Ação", "Ecchi"]);
        assert_eq!(
            names(&w, TaxonomyKind::Tag),
            ["Magia", "Kaiju"],
            "no spoilers, no weak ones"
        );
        assert_eq!(
            (w.authors, w.artists),
            (vec!["Ana One".to_string()], vec!["Bia Two".to_string()])
        );
    }

    #[test]
    fn leaves_out_prose_and_refuses_minors_in_adult_works() {
        let mut v = anilist();
        v["data"]["Media"]["format"] = json!("NOVEL");
        let a: AlAnswer = serde_json::from_value(v).unwrap();
        assert_eq!(a.data.media.unwrap().work(), Found::Nothing);

        let mut v = anilist();
        v["data"]["Media"]["isAdult"] = json!(true);
        let a: AlAnswer = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(
            work(a.data.media.unwrap().work()).content_rating,
            ContentRating::Mature
        );
        v["data"]["Media"]["isAdult"] = json!(false);
        v["data"]["Media"]["tags"][0]["name"] = json!("Gore");
        let a: AlAnswer = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(
            work(a.data.media.unwrap().work()).content_rating,
            ContentRating::Mature,
            "violence counts too"
        );
        v["data"]["Media"]["isAdult"] = json!(true);
        v["data"]["Media"]["tags"][0]["name"] = json!("Shota");
        let a: AlAnswer = serde_json::from_value(v).unwrap();
        let m = a.data.media.unwrap();
        assert!(m.hit().is_none());
        assert_eq!(m.work(), Found::Refused);
    }

    fn mangaupdates() -> serde_json::Value {
        json!({
            "series_id": 51239621230_u64, "title": "Someone&#039;s Sea", "type": "Manga", "year": "1989-1991",
            "description": "From **Nobody**:  \nSee [here](https://example.com/a) for *more*.",
            "image": { "url": { "original": "https://cdn.mangaupdates.com/image/x.png", "thumb": "https://cdn.mangaupdates.com/image/thumb/x.png" } },
            "genres": [{ "genre": "Sci-fi" }, { "genre": "Mature" }, { "genre": "Seinen" }],
            "categories": [{ "category": "Male Protagonist/s", "votes": 9 }, { "category": "Magic", "votes": 12 }, { "category": "Wrong", "votes": 0 }],
            "status": "5 Volumes (Complete)\n\n*Ongoing in English*", "completed": true,
            "associated": [{ "title": "誰かの海" }],
            "authors": [{ "name": "DOE Jane", "type": "Author" }, { "name": "CLAMP", "type": "Artist" }]
        })
    }

    #[test]
    fn reads_mangaupdates() {
        let s: MuSeries = serde_json::from_value(mangaupdates()).unwrap();
        assert_eq!(
            s.hit().unwrap().thumb_url.as_deref(),
            Some("https://cdn.mangaupdates.com/image/thumb/x.png")
        );
        let w = work(s.work());
        assert_eq!(w.title, "Someone's Sea");
        assert_eq!(w.synopsis, "From Nobody:\nSee here for more.");
        assert_eq!(
            (w.release_year, w.status),
            (Some(1989), Some(WorkStatus::Completed))
        );
        assert_eq!(w.content_rating, ContentRating::Mature);
        assert_eq!(names(&w, TaxonomyKind::Genre), ["Ficção científica"]);
        assert_eq!(names(&w, TaxonomyKind::Category), ["Seinen"]);
        assert_eq!(
            names(&w, TaxonomyKind::Tag),
            ["Magia", "Protagonista masculino"]
        );
        assert_eq!(
            (w.authors, w.artists),
            (vec!["Jane Doe".to_string()], vec!["CLAMP".to_string()])
        );

        let mut v = mangaupdates();
        for k in [
            "genres",
            "categories",
            "associated",
            "authors",
            "status",
            "image",
        ] {
            v[k] = serde_json::Value::Null;
        }
        v["type"] = json!("Novel");
        let s: MuSeries = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(s.work(), Found::Nothing);
        v["type"] = json!("Manhwa");
        let s: MuSeries = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(work(s.work()).status, None);
        v["genres"] = json!([{ "genre": "Lolicon" }]);
        let s: MuSeries = serde_json::from_value(v).unwrap();
        assert_eq!(s.work(), Found::Refused);
    }

    #[test]
    fn covers_only_come_from_the_source() {
        let ok = |u| cover_url(WorkSource::Anilist, u).is_some();
        assert!(ok("https://s4.anilist.co/file/x.jpg"));
        for bad in [
            "http://s4.anilist.co/x.jpg",
            "https://s4.anilist.co:8443/x.jpg",
            "https://a@s4.anilist.co/x.jpg",
            "https://s4.anilist.co.example.com/x.jpg",
            "https://127.0.0.1/x.jpg",
            "file:///etc/passwd",
            "cover",
        ] {
            assert!(!ok(bad), "{bad}");
        }
        assert_eq!(image_type(b"<svg onload=x>"), None);
    }

    /// Asks the real ones: `cargo test -p infrastructure -- --ignored real`.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn real_sources_still_answer_the_same_way() {
        let s = PublicSources::new().unwrap();
        for source in WorkSource::ALL {
            let hits = s.search(*source, "Berserk").await.unwrap();
            let hit = hits.iter().find(|h| h.title == "Berserk").unwrap();
            let thumb = s.cover(*source, hit.thumb_url.as_ref().unwrap());
            assert!(thumb.await.unwrap().bytes.len() > 500);
            let w = work(s.find(*source, &hit.external_id).await.unwrap());
            println!("{w:#?}");
            assert_eq!(w.content_rating, ContentRating::Mature, "{source}");
            assert_eq!((w.work_type, w.release_year), (WorkType::Manga, Some(1989)));
            assert!(
                w.authors.iter().any(|a| a.contains("Miura")),
                "{:?}",
                w.authors
            );
            let cover = s.cover(*source, &w.cover_url.unwrap()).await.unwrap();
            assert!(cover.bytes.len() > 1000);
            assert_eq!(
                s.find(*source, "999999999999999").await.ok(),
                Some(Found::Nothing),
                "{source}"
            );
        }
    }

    #[test]
    fn odd_text_does_not_break() {
        for s in [
            "~!open",
            "a < b & c",
            "<",
            "](",
            "[x](y",
            "&#0;&#xZZ;&é;",
            "~!~",
            "<é>",
        ] {
            let _ = plain(s);
        }
        assert_eq!(plain("a < b & c"), "a < b & c");
    }
}
