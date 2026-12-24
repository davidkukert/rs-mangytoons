use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Timestamp;

text_enum! {
    pub enum ChapterStatus {
        Draft => "draft",
        Published => "published",
    }
}

text_enum! {
    pub enum MediaKind {
        Cover => "cover",
        Page => "page",
        Avatar => "avatar",
        Other => "other",
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Volume {
    pub id: Uuid,
    pub work_id: Uuid,
    pub number: i32,
    pub title: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub deleted_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Chapter {
    pub id: Uuid,
    pub work_id: Uuid,
    pub volume_id: Option<Uuid>,
    pub number: f64,
    pub title: String,
    pub language: String,
    pub position: i32,
    pub publication_status: ChapterStatus,
    pub page_count: i32,
    pub published_at: Option<Timestamp>,
    /// When the periodic job will publish this draft.
    pub scheduled_at: Option<Timestamp>,
    /// Until then only subscribers read it.
    pub free_at: Option<Timestamp>,
    /// Paid with no date to be free.
    pub held: bool,
    pub created_by: Option<Uuid>,
    pub updated_by: Option<Uuid>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub deleted_at: Option<Timestamp>,
}

impl Chapter {
    /// Not free for everyone yet.
    pub fn is_paid(&self) -> bool {
        self.held || self.free_at.is_some_and(|f| f > chrono::Utc::now())
    }

    /// Human friendly chapter number: `12` or `12.5`.
    pub fn display_number(&self) -> String {
        display_number(self.number)
    }
}

/// Human friendly chapter number: `12` or `12.5`.
pub fn display_number(number: f64) -> String {
    if number.fract() == 0.0 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Media {
    pub id: Uuid,
    pub kind: MediaKind,
    pub storage_key: String,
    pub content_type: String,
    pub byte_size: i64,
    pub width: i32,
    pub height: i32,
    pub checksum_sha256: String,
    pub original_filename: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: Timestamp,
    pub deleted_at: Option<Timestamp>,
    /// Smaller copies, narrowest first (empty when none were generated).
    #[cfg_attr(feature = "sqlx", sqlx(json))]
    pub variants: Vec<MediaVariant>,
}

/// A resized copy of a stored image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaVariant {
    pub width: i32,
    pub height: i32,
    pub storage_key: String,
    pub content_type: String,
    pub byte_size: i64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Page {
    pub id: Uuid,
    pub chapter_id: Uuid,
    pub media_id: Uuid,
    pub page_number: i32,
    pub created_at: Timestamp,
}
