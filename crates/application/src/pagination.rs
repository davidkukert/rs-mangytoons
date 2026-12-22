//! Cursor pagination helpers. Cursors are opaque base64url-encoded JSON.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use domain::Timestamp;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use uuid::Uuid;

use crate::{AppError, AppResult};

pub const DEFAULT_PAGE_SIZE: i32 = 20;
pub const MAX_PAGE_SIZE: i32 = 100;

/// Position in a list ordered by time, then id.
#[derive(Serialize, Deserialize)]
pub(crate) struct TimeCursor(pub Timestamp, pub Uuid);

#[derive(Debug, Clone, Default)]
pub struct PageRequest {
    pub first: Option<i32>,
    pub after: Option<String>,
}

impl PageRequest {
    pub fn new(first: Option<i32>, after: Option<String>) -> Self {
        Self { first, after }
    }

    /// Validated page size.
    pub fn size(&self) -> AppResult<i64> {
        let first = self.first.unwrap_or(DEFAULT_PAGE_SIZE);
        if !(1..=MAX_PAGE_SIZE).contains(&first) {
            return Err(AppError::validation(
                "first",
                &format!("must be between 1 and {MAX_PAGE_SIZE}"),
            ));
        }
        Ok(first as i64)
    }

    pub fn cursor<T: DeserializeOwned>(&self) -> AppResult<Option<T>> {
        self.after
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(decode_cursor)
            .transpose()
    }
}

#[derive(Debug, Clone)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
    pub total_count: i64,
}

impl<T> Page<T> {
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> Page<U> {
        Page {
            items: self.items.into_iter().map(f).collect(),
            has_next_page: self.has_next_page,
            end_cursor: self.end_cursor,
            total_count: self.total_count,
        }
    }

    /// Builds a page from `size + 1` fetched rows.
    pub fn from_rows<R>(
        mut rows: Vec<R>,
        size: i64,
        total_count: i64,
        cursor_of: impl Fn(&R) -> String,
        into_item: impl FnMut(R) -> T,
    ) -> Self {
        let has_next_page = rows.len() as i64 > size;
        rows.truncate(size as usize);
        let end_cursor = rows.last().map(&cursor_of);
        Page {
            items: rows.into_iter().map(into_item).collect(),
            has_next_page,
            end_cursor,
            total_count,
        }
    }
}

pub fn encode_cursor<T: Serialize>(value: &T) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(value).unwrap_or_default())
}

pub fn decode_cursor<T: DeserializeOwned>(cursor: &str) -> AppResult<T> {
    let bytes = URL_SAFE_NO_PAD
        .decode(cursor)
        .map_err(|_| AppError::validation("after", "invalid cursor"))?;
    serde_json::from_slice(&bytes).map_err(|_| AppError::validation("after", "invalid cursor"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_size_bounds() {
        assert_eq!(PageRequest::default().size().unwrap(), 20);
        assert!(PageRequest::new(Some(0), None).size().is_err());
        assert!(PageRequest::new(Some(101), None).size().is_err());
        assert_eq!(PageRequest::new(Some(100), None).size().unwrap(), 100);
    }

    #[test]
    fn cursor_roundtrip_and_garbage() {
        let c = encode_cursor(&("x", 1));
        let back: (String, i32) = decode_cursor(&c).unwrap();
        assert_eq!(back, ("x".to_string(), 1));
        assert!(decode_cursor::<(String, i32)>("!!!").is_err());
    }

    #[test]
    fn from_rows_detects_next_page() {
        let page = Page::from_rows(vec![1, 2, 3], 2, 3, |r| r.to_string(), |r| r);
        assert!(page.has_next_page);
        assert_eq!(page.items, vec![1, 2]);
        assert_eq!(page.end_cursor.as_deref(), Some("2"));
    }
}
