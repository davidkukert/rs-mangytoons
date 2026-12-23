//! Public catalogs that describe works: what they are called, how their links
//! look and how their words translate to this catalog.

use serde::Serialize;

use crate::{
    catalog::{ContentRating, ReadingDirection, TaxonomyKind, WorkStatus, WorkType},
    validation::slugify,
};

text_enum! {
    pub enum WorkSource {
        Anilist => "anilist",
        Mangaupdates => "mangaupdates",
    }
}

impl WorkSource {
    /// Page of a work there.
    pub fn page_url(self, external_id: &str) -> String {
        match self {
            WorkSource::Anilist => format!("https://anilist.co/manga/{external_id}"),
            WorkSource::Mangaupdates => format!(
                "https://www.mangaupdates.com/series/{}",
                external_id.parse().map(to_base36).unwrap_or_default()
            ),
        }
    }

    /// The only server its covers come from.
    pub fn cover_host(self) -> &'static str {
        match self {
            WorkSource::Anilist => "s4.anilist.co",
            WorkSource::Mangaupdates => "cdn.mangaupdates.com",
        }
    }

    /// The source and the id in a pasted link.
    pub fn from_link(text: &str) -> Option<(Self, String)> {
        let rest = text
            .trim()
            .strip_prefix("https://")
            .or_else(|| text.trim().strip_prefix("http://"))?;
        let rest = rest.strip_prefix("www.").unwrap_or(rest);
        let mut parts = rest.split(['/', '?', '#']);
        let (host, kind, id) = (parts.next()?, parts.next()?, parts.next()?);
        match (host, kind) {
            ("anilist.co", "manga") => Some((Self::Anilist, id.to_string())),
            ("mangaupdates.com", "series") if id.len() <= 12 => {
                let n = u64::from_str_radix(id, 36).ok()?;
                Some((Self::Mangaupdates, n.to_string()))
            }
            _ => None,
        }
        .filter(|(_, id)| is_external_id(id))
    }
}

/// Every source numbers its works.
pub fn is_external_id(id: &str) -> bool {
    (1..=18).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn to_base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.iter().rev().map(|b| char::from(*b)).collect()
}

/// A line of the search results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceHit {
    pub external_id: String,
    pub title: String,
    pub work_type: WorkType,
    pub release_year: Option<i32>,
    pub status: Option<WorkStatus>,
    /// Small cover, in the source.
    pub thumb_url: Option<String>,
}

/// What a source says about a work, already in the words of this catalog.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceWork {
    pub external_id: String,
    pub title: String,
    pub alt_titles: Vec<String>,
    /// Plain text, usually in English.
    pub synopsis: String,
    pub work_type: WorkType,
    pub status: Option<WorkStatus>,
    pub original_language: Option<String>,
    pub origin_country: Option<String>,
    pub release_year: Option<i32>,
    pub content_rating: ContentRating,
    pub reading_direction: ReadingDirection,
    pub terms: Vec<SourceTerm>,
    pub authors: Vec<String>,
    pub artists: Vec<String>,
    #[serde(skip)]
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceTerm {
    pub kind: TaxonomyKind,
    pub name: String,
}

impl SourceTerm {
    /// The Portuguese name of a word of a source; as it came when unknown.
    pub fn translate(word: &str, otherwise: TaxonomyKind) -> Self {
        let key = slugify(word);
        match WORDS.iter().find(|(en, _, _)| *en == key) {
            Some((_, kind, name)) => Self {
                kind: *kind,
                name: (*name).to_string(),
            },
            None => Self {
                kind: otherwise,
                name: word.trim().to_string(),
            },
        }
    }
}

const G: TaxonomyKind = TaxonomyKind::Genre;
const C: TaxonomyKind = TaxonomyKind::Category;
const T: TaxonomyKind = TaxonomyKind::Tag;
/// Slug of the English word, where it goes here and its name in Portuguese.
const WORDS: &[(&str, TaxonomyKind, &str)] = &[
    ("action", G, "Ação"),
    ("adventure", G, "Aventura"),
    ("comedy", G, "Comédia"),
    ("drama", G, "Drama"),
    ("ecchi", G, "Ecchi"),
    ("fantasy", G, "Fantasia"),
    ("harem", G, "Harém"),
    ("historical", G, "Histórico"),
    ("horror", G, "Terror"),
    ("mahou-shoujo", G, "Garota mágica"),
    ("mecha", G, "Mecha"),
    ("music", G, "Música"),
    ("mystery", G, "Mistério"),
    ("psychological", G, "Psicológico"),
    ("romance", G, "Romance"),
    ("sci-fi", G, "Ficção científica"),
    ("slice-of-life", G, "Slice of life"),
    ("sports", G, "Esportes"),
    ("supernatural", G, "Sobrenatural"),
    ("thriller", G, "Suspense"),
    ("tragedy", G, "Tragédia"),
    ("josei", C, "Josei"),
    ("seinen", C, "Seinen"),
    ("shoujo", C, "Shoujo"),
    ("shounen", C, "Shounen"),
    ("boys-love", T, "Boys' love"),
    ("shounen-ai", T, "Boys' love"),
    ("yaoi", T, "Boys' love"),
    ("yuri", T, "Yuri"),
    ("shoujo-ai", T, "Yuri"),
    ("age-gap", T, "Diferença de idade"),
    ("anti-hero", T, "Anti-herói"),
    ("assassins", T, "Assassinos"),
    ("cooking", T, "Culinária"),
    ("food", T, "Culinária"),
    ("cyberpunk", T, "Cyberpunk"),
    ("demons", T, "Demônios"),
    ("detective", T, "Detetive"),
    ("dragons", T, "Dragões"),
    ("dungeon", T, "Masmorra"),
    ("dystopian", T, "Distopia"),
    ("family-life", T, "Vida em família"),
    ("female-protagonist", T, "Protagonista feminina"),
    ("found-family", T, "Família por escolha"),
    ("full-color", T, "Colorido"),
    ("gender-bender", T, "Troca de gênero"),
    ("ghost", T, "Fantasmas"),
    ("gods", T, "Deuses"),
    ("isekai", T, "Isekai"),
    ("gore", T, "Violência extrema"),
    ("long-strip", T, "Rolagem vertical"),
    ("magic", T, "Magia"),
    ("male-protagonist", T, "Protagonista masculino"),
    ("martial-arts", T, "Artes marciais"),
    ("medicine", T, "Medicina"),
    ("military", T, "Militar"),
    ("monster", T, "Monstros"),
    ("monsters", T, "Monstros"),
    ("necromancy", T, "Necromancia"),
    ("ninja", T, "Ninja"),
    ("nudity", T, "Nudez"),
    ("philosophy", T, "Filosofia"),
    ("pirates", T, "Piratas"),
    ("politics", T, "Política"),
    ("post-apocalyptic", T, "Pós-apocalíptico"),
    ("reincarnation", T, "Reencarnação"),
    ("revenge", T, "Vingança"),
    ("samurai", T, "Samurai"),
    ("school", T, "Escola"),
    ("school-life", T, "Escola"),
    ("super-power", T, "Superpoderes"),
    ("superhero", T, "Super-heróis"),
    ("survival", T, "Sobrevivência"),
    ("swordplay", T, "Espadas"),
    ("time-manipulation", T, "Viagem no tempo"),
    ("time-travel", T, "Viagem no tempo"),
    ("travel", T, "Viagem"),
    ("urban-fantasy", T, "Fantasia urbana"),
    ("vampire", T, "Vampiros"),
    ("video-games", T, "Jogos"),
    ("villainess", T, "Vilã"),
    ("war", T, "Guerra"),
    ("work", T, "Trabalho"),
    ("zombie", T, "Zumbis"),
];

/// Same person whatever the order of the names, the case and the accents.
pub fn person_key(name: &str) -> String {
    let slug = slugify(name);
    if slug.is_empty() {
        return name.trim().to_lowercase();
    }
    let mut parts: Vec<&str> = slug.split('-').collect();
    parts.sort_unstable();
    parts.join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_say_the_source_and_the_work() {
        let id = |s| WorkSource::from_link(s);
        assert_eq!(
            id("https://anilist.co/manga/105398/Solo-Leveling/"),
            Some((WorkSource::Anilist, "105398".into()))
        );
        let mu = Some((WorkSource::Mangaupdates, "51239621230".to_string()));
        assert_eq!(
            id(" https://www.mangaupdates.com/series/njeqwry/berserk"),
            mu
        );
        assert_eq!(id("https://mangaupdates.com/series/njeqwry?x=1"), mu);
        for other in [
            "Berserk",
            "https://anilist.co/anime/1/x",
            "https://anilist.co/manga/abc",
            "https://anilist.co.example.com/manga/1",
            "https://mangaupdates.com/series/!!",
        ] {
            assert_eq!(id(other), None, "{other}");
        }
    }

    #[test]
    fn pages_are_made_from_the_id() {
        for (s, n) in [
            (WorkSource::Anilist, "30002"),
            (WorkSource::Mangaupdates, "51239621230"),
        ] {
            let url = s.page_url(n);
            assert_eq!(
                WorkSource::from_link(&url),
                Some((s, n.to_string())),
                "{url}"
            );
        }
    }

    #[test]
    fn words_become_portuguese() {
        let t = |w| SourceTerm::translate(w, TaxonomyKind::Tag);
        assert_eq!(
            (t("Sci-Fi").kind, t("Sci-fi").name.as_str()),
            (TaxonomyKind::Genre, "Ficção científica")
        );
        assert_eq!(t("Seinen").kind, TaxonomyKind::Category);
        assert_eq!(
            (t("Kaiju").kind, t(" Kaiju ").name.as_str()),
            (TaxonomyKind::Tag, "Kaiju")
        );
        for (en, _, _) in WORDS {
            assert_eq!(slugify(en), *en);
        }
    }

    #[test]
    fn the_order_of_a_name_does_not_matter() {
        assert_eq!(person_key("MIURA Kentaro"), person_key("Kentaro Miura"));
        assert_ne!(person_key("Kentaro Miura"), person_key("Kouji Mori"));
        assert_eq!(person_key(" 三浦 "), "三浦");
    }
}
