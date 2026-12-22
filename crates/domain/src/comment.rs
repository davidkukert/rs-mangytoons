//! Comments on chapters and the rules of their text.

use serde::Serialize;
use uuid::Uuid;

use crate::{validation::fold_accent, Timestamp};

pub const MAX_COMMENT: usize = 1000;
pub const MAX_BANNED_WORD: usize = 60;

text_enum! {
    pub enum CommentReason {
        Offensive => "offensive",
        Spoiler => "spoiler",
        Spam => "spam",
        Other => "other",
    }
}

/// What a moderator decides about a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moderation {
    /// It is fine: leaves the queue.
    Keep,
    /// Fine, but the text must be covered.
    MarkSpoiler,
    /// Out of sight; can be restored.
    Hide,
    Restore,
    /// Erases the text for good.
    Delete,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Comment {
    pub id: Uuid,
    /// Of the chapter.
    pub work_id: Option<Uuid>,
    /// The chapter or the list it is on.
    pub chapter_id: Option<Uuid>,
    pub list_id: Option<Uuid>,
    /// The comment it answers.
    pub parent_id: Option<Uuid>,
    /// `None` when the account was removed.
    pub user_id: Option<Uuid>,
    /// Empty when deleted.
    pub body: String,
    pub spoiler: bool,
    pub version: i32,
    pub created_at: Timestamp,
    pub edited_at: Option<Timestamp>,
    pub hidden_at: Option<Timestamp>,
    pub deleted_at: Option<Timestamp>,
    pub queued_at: Option<Timestamp>,
    /// Banned words found in the text.
    pub words: Vec<String>,
}

/// Where a conversation happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentPlace {
    Chapter(Uuid),
    List(Uuid),
}

impl Comment {
    pub fn place(&self) -> Option<CommentPlace> {
        self.chapter_id
            .map(CommentPlace::Chapter)
            .or(self.list_id.map(CommentPlace::List))
    }

    pub fn is_visible(&self) -> bool {
        self.hidden_at.is_none() && self.deleted_at.is_none()
    }
}

/// The text as stored: no invisible control or direction characters, no long
/// runs of empty lines.
pub fn clean_comment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut breaks = 0;
    for c in input.replace("\r\n", "\n").trim().chars() {
        let hidden = (c.is_control() && c != '\n')
            || matches!(c, '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}');
        if hidden {
            continue;
        }
        breaks = if c == '\n' { breaks + 1 } else { 0 };
        if breaks <= 2 {
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// Lower case words without accents, separated by single spaces.
pub fn fold_words(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars().flat_map(fold_accent) {
        if matches!(c, '\u{0300}'..='\u{036F}') {
            continue; // accent written as a separate character
        }
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim_end().to_string()
}

/// Which banned words (or expressions) the text has, as whole words. `banned`
/// has `(folded, as written)`.
pub fn find_banned(text: &str, banned: &[(String, String)]) -> Vec<String> {
    let text = format!(" {} ", fold_words(text));
    banned
        .iter()
        .filter(|(folded, _)| text.contains(&format!(" {folded} ")))
        .map(|(_, word)| word.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banned_words_ignore_case_accents_and_punctuation() {
        let banned: Vec<_> = ["Pântano", "vai embora"]
            .iter()
            .map(|w| (fold_words(w), w.to_string()))
            .collect();
        let found = |t: &str| find_banned(t, &banned);
        assert_eq!(found("que PANTANO!"), ["Pântano"]);
        assert_eq!(found("pa\u{0302}ntano"), ["Pântano"]);
        assert_eq!(found("Vai,\nembora... pântano"), ["Pântano", "vai embora"]);
        // only whole words
        assert!(found("pantanoso, vai emborar").is_empty());
        assert!(found("").is_empty());
    }

    #[test]
    fn text_is_cleaned() {
        assert_eq!(
            clean_comment("  oi\r\n\n\n\n\nt\u{202E}udo\u{0007} bem \u{200B} "),
            "oi\n\ntudo bem"
        );
        assert_eq!(clean_comment("\u{200B}\n "), "");
        // emoji joined by U+200D stay whole
        assert_eq!(clean_comment("👩\u{200D}🚀"), "👩\u{200D}🚀");
    }
}
