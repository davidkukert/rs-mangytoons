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
        self.deleted_at.is_none() && self.publication_status == PublicationStatus::Published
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
