use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

text_enum! {
    pub enum WorkType {
        Manga => "manga",
        Manhwa => "manhwa",
        Manhua => "manhua",
        Webtoon => "webtoon",
        Comic => "comic",
        Other => "other",
    }
}

text_enum! {
    /// Publication progress of the work itself (not of the platform entry).
    pub enum WorkStatus {
        Ongoing => "ongoing",
        Completed => "completed",
        Hiatus => "hiatus",
        Cancelled => "cancelled",
        Upcoming => "upcoming",
    }
}

text_enum! {
    /// Visibility of the work on the platform.
    pub enum PublicationStatus {
        Draft => "draft",
        Published => "published",
        Archived => "archived",
    }
}

text_enum! {
    pub enum ContentRating {
        Safe => "safe",
        Suggestive => "suggestive",
        Mature => "mature",
    }
}

text_enum! {
    pub enum ReadingDirection {
        Rtl => "rtl",
        Ltr => "ltr",
        Vertical => "vertical",
    }
}

text_enum! {
    pub enum CreatorRole {
        Author => "author",
        Artist => "artist",
    }
}

text_enum! {
    /// Genres, categories and tags share the same shape.
    pub enum TaxonomyKind {
        Genre => "genre",
        Category => "category",
        Tag => "tag",
    }
}

impl TaxonomyKind {
    pub fn table(self) -> &'static str {
        match self {
            TaxonomyKind::Genre => "genres",
            TaxonomyKind::Category => "categories",
            TaxonomyKind::Tag => "tags",
        }
    }
    pub fn link_table(self) -> &'static str {
        match self {
            TaxonomyKind::Genre => "work_genres",
            TaxonomyKind::Category => "work_categories",
            TaxonomyKind::Tag => "work_tags",
        }
    }
    pub fn link_column(self) -> &'static str {
        match self {
            TaxonomyKind::Genre => "genre_id",
            TaxonomyKind::Category => "category_id",
            TaxonomyKind::Tag => "tag_id",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Work {
    pub id: Uuid,
    pub slug: String,
    pub title: String,
    pub alt_titles: Vec<String>,
    pub synopsis: String,
    /// It came in another language and nobody has rewritten it yet.
    pub synopsis_untranslated: bool,
    /// How its link looks elsewhere. Empty: see `shared_title`.
    pub share_title: String,
    pub share_description: String,
    /// Readers see when its next chapters come out.
    pub show_schedule: bool,
    /// For adults, while those are off for the whole site: nobody sees it.
    pub off_air: bool,
    pub work_type: WorkType,
    pub status: WorkStatus,
    pub publication_status: PublicationStatus,
    pub original_language: String,
    pub origin_country: Option<String>,
    pub release_year: Option<i32>,
    pub content_rating: ContentRating,
    pub reading_direction: ReadingDirection,
    pub cover_media_id: Option<Uuid>,
    pub metadata: serde_json::Value,
    pub view_count: i64,
    // totals kept by the database, not part of the audited state
    #[serde(skip)]
    pub rating_count: i64,
    #[serde(skip)]
    pub rating_sum: i64,
    pub published_at: Option<Timestamp>,
    pub last_chapter_at: Option<Timestamp>,
    pub created_by: Option<Uuid>,
    pub updated_by: Option<Uuid>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub deleted_at: Option<Timestamp>,
}

impl Work {
    /// Whether anonymous readers may see this work.
    pub fn is_publicly_visible(&self) -> bool {
        self.deleted_at.is_none()
            && self.publication_status == PublicationStatus::Published
            && !self.off_air
    }

    pub fn shared_title(&self) -> &str {
        if self.share_title.is_empty() {
            &self.title
        } else {
            &self.share_title
        }
    }

    /// What was written for it, or the start of the synopsis. Empty when the
    /// synopsis is still in another language.
    pub fn shared_description(&self) -> String {
        if !self.share_description.is_empty() {
            self.share_description.clone()
        } else if self.synopsis_untranslated {
            String::new()
        } else {
            clip(&self.synopsis, MAX_SHARE_DESCRIPTION)
        }
    }

    /// Text indexed for search: title plus alternative titles, lower-cased.
    pub fn build_search_text(title: &str, alt_titles: &[String]) -> String {
        let mut text = title.to_lowercase();
        for alt in alt_titles {
            text.push(' ');
            text.push_str(&alt.to_lowercase());
        }
        text
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Creator {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub alt_names: Vec<String>,
    pub bio: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub deleted_at: Option<Timestamp>,
}

/// A genre, category or tag.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Term {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub deleted_at: Option<Timestamp>,
}

pub const MAX_SHARE_DESCRIPTION: usize = 200;

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// In one line, cut between words.
pub fn clip(text: &str, max: usize) -> String {
    let text = one_line(text);
    if text.chars().count() <= max {
        return text;
    }
    let cut: String = text.chars().take(max - 1).collect();
    let end = cut.rfind(' ').filter(|i| *i > 0).unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end_matches([',', ';', ':', ' ']))
}

/// Editable fields of a work, validated before persisting.
#[derive(Debug, Clone, Serialize)]
pub struct WorkDraft {
    pub slug: String,
    pub title: String,
    pub alt_titles: Vec<String>,
    pub synopsis: String,
    pub synopsis_untranslated: bool,
    /// How its link looks elsewhere. Empty: see `shared_title`.
    pub share_title: String,
    pub share_description: String,
    /// Readers see when its next chapters come out.
    pub show_schedule: bool,
    pub work_type: WorkType,
    pub status: WorkStatus,
    pub original_language: String,
    pub origin_country: Option<String>,
    pub release_year: Option<i32>,
    pub content_rating: ContentRating,
    pub reading_direction: ReadingDirection,
    pub metadata: serde_json::Value,
}

impl WorkDraft {
    pub fn from_work(w: &Work) -> Self {
        Self {
            slug: w.slug.clone(),
            title: w.title.clone(),
            alt_titles: w.alt_titles.clone(),
            synopsis: w.synopsis.clone(),
            synopsis_untranslated: w.synopsis_untranslated,
            share_title: w.share_title.clone(),
            share_description: w.share_description.clone(),
            show_schedule: w.show_schedule,
            work_type: w.work_type,
            status: w.status,
            original_language: w.original_language.clone(),
            origin_country: w.origin_country.clone(),
            release_year: w.release_year,
            content_rating: w.content_rating,
            reading_direction: w.reading_direction,
            metadata: w.metadata.clone(),
        }
    }

    /// Trims/normalizes values and validates every field.
    pub fn normalize_and_validate(&mut self) -> Result<(), crate::DomainError> {
        use crate::validation::*;
        self.title = self.title.trim().to_string();
        self.synopsis = self.synopsis.trim().to_string();
        self.synopsis_untranslated &= !self.synopsis.is_empty();
        self.share_title = one_line(&self.share_title);
        self.share_description = one_line(&self.share_description);
        self.slug = if self.slug.trim().is_empty() {
            slugify(&self.title)
        } else {
            self.slug.trim().to_string()
        };
        self.alt_titles = clean_list(&self.alt_titles, 20, 300);
        self.original_language = self.original_language.trim().to_string();
        self.origin_country = self
            .origin_country
            .as_ref()
            .map(|c| c.trim().to_uppercase())
            .filter(|c| !c.is_empty());
        let mut v = crate::error::Validator::new();
        v.add(validate_len("title", &self.title, 1, 300))
            .add(validate_slug("slug", &self.slug))
            .add(validate_len("synopsis", &self.synopsis, 0, 10_000))
            .add(validate_len("shareTitle", &self.share_title, 0, 100))
            .add(validate_len(
                "shareDescription",
                &self.share_description,
                0,
                MAX_SHARE_DESCRIPTION,
            ))
            .add(validate_language(
                "originalLanguage",
                &self.original_language,
            ));
        if let Some(c) = &self.origin_country {
            v.add(validate_country("originCountry", c));
        }
        if let Some(y) = self.release_year {
            v.check(
                (1800..=2200).contains(&y),
                "releaseYear",
                "must be between 1800 and 2200",
            );
        }
        v.check(
            self.metadata.is_object(),
            "metadata",
            "must be a JSON object",
        );
        v.check(
            self.metadata.to_string().len() <= 16 * 1024,
            "metadata",
            "too large (max 16 KiB)",
        );
        v.finish()
    }
}

/// Editable fields of a creator, genre, category or tag.
pub fn normalize_named(
    slug: &str,
    name: &str,
    max_name: usize,
) -> Result<(String, String), crate::DomainError> {
    use crate::validation::*;
    let name = name.trim().to_string();
    let slug = if slug.trim().is_empty() {
        slugify(&name)
    } else {
        slug.trim().to_string()
    };
    crate::error::Validator::new()
        .add(validate_len("name", &name, 1, max_name))
        .add(validate_slug("slug", &slug))
        .finish()?;
    Ok((slug, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_between_words() {
        assert_eq!(clip("  Uma \n história ", 200), "Uma história");
        assert_eq!(clip("Um café na lua, sozinho", 18), "Um café na lua…");
        assert_eq!(clip(&"é".repeat(30), 10).chars().count(), 10);
    }

    fn draft() -> WorkDraft {
        WorkDraft {
            slug: String::new(),
            title: "  Céu Partido ".into(),
            alt_titles: vec!["Broken Sky".into(), "broken sky".into(), " ".into()],
            synopsis: String::new(),
            synopsis_untranslated: false,
            share_title: String::new(),
            share_description: String::new(),
            show_schedule: false,
            work_type: WorkType::Manga,
            status: WorkStatus::Ongoing,
            original_language: "ja".into(),
            origin_country: Some("jp".into()),
            release_year: Some(2020),
            content_rating: ContentRating::Safe,
            reading_direction: ReadingDirection::Rtl,
            metadata: serde_json::json!({}),
        }
    }

    #[test]
    fn draft_normalizes() {
        let mut d = draft();
        d.normalize_and_validate().unwrap();
        assert_eq!(d.slug, "ceu-partido");
        assert_eq!(d.title, "Céu Partido");
        assert_eq!(d.alt_titles, vec!["Broken Sky"]);
        assert_eq!(d.origin_country.as_deref(), Some("JP"));
    }

    #[test]
    fn draft_reports_all_errors() {
        let mut d = draft();
        d.title = String::new();
        d.slug = "Bad Slug".into();
        d.release_year = Some(1);
        d.metadata = serde_json::json!([1]);
        let crate::DomainError::Validation(errs) = d.normalize_and_validate().unwrap_err();
        let fields: Vec<_> = errs.iter().map(|e| e.field.as_str()).collect();
        for f in ["title", "slug", "releaseYear", "metadata"] {
            assert!(fields.contains(&f), "{f} missing in {fields:?}");
        }
    }

    #[test]
    fn search_text_includes_alt_titles() {
        assert_eq!(Work::build_search_text("Céu", &["Sky".into()]), "céu sky");
    }
}
