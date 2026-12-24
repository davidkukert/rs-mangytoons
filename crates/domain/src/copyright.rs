//! Requests from copyright holders to take works or chapters down.

use uuid::Uuid;

use crate::Timestamp;

/// Days the team has to answer.
pub const ANSWER_DAYS: i64 = 5;
/// Days the link that confirms the e-mail works; later the request is erased.
pub const CONFIRM_DAYS: i64 = 3;
pub const MAX_TEXT: usize = 4000;

text_enum! {
    pub enum ClaimStatus {
        /// The e-mail was not confirmed: the team does not see it.
        Unconfirmed => "unconfirmed",
        Open => "open",
        Rejected => "rejected",
        /// The content is down.
        Upheld => "upheld",
        /// It was down, and a decision brought it back.
        Restored => "restored",
    }
}

text_enum! {
    pub enum ClaimRole {
        Holder => "holder",
        Representative => "representative",
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Claim {
    pub id: Uuid,
    pub number: i64,
    pub claimant: String,
    pub email: String,
    pub role: ClaimRole,
    pub holder: String,
    pub work_id: Option<Uuid>,
    pub work_title: String,
    /// Empty: the whole work.
    pub chapter_ids: Vec<Uuid>,
    /// As the person wrote them.
    pub chapters: String,
    pub proof: String,
    pub status: ClaimStatus,
    pub created_at: Timestamp,
    pub due_at: Option<Timestamp>,
    pub decided_at: Option<Timestamp>,
    pub answer: String,
    pub answered_at: Option<Timestamp>,
    pub work_was_public: bool,
    pub were_public: Vec<Uuid>,
    pub contest: String,
    pub contested_at: Option<Timestamp>,
    pub settled_at: Option<Timestamp>,
}

impl Claim {
    /// Contested by who published it, without an answer yet.
    pub fn is_contested(&self) -> bool {
        self.status == ClaimStatus::Upheld
            && self.contested_at.is_some()
            && self.settled_at.is_none()
    }
}

/// `1, 3-5, 7.5` as ranges of chapter numbers. `None` when it is not a list
/// like that.
pub fn chapter_ranges(text: &str) -> Option<Vec<(f64, f64)>> {
    let number = |s: &str| {
        s.trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.0)
    };
    let ranges: Option<Vec<_>> = text
        .split([',', ';', '\n'])
        .filter(|p| !p.trim().is_empty())
        .map(|p| match p.split_once('-') {
            Some((a, b)) => Some((number(a)?, number(b)?)).filter(|(a, b)| a <= b),
            None => number(p).map(|n| (n, n)),
        })
        .collect();
    ranges.filter(|r| !r.is_empty() && r.len() <= 200)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lists_of_chapters() {
        assert_eq!(
            chapter_ranges("1, 3 - 5;7.5\n"),
            Some(vec![(1.0, 1.0), (3.0, 5.0), (7.5, 7.5)])
        );
        for bad in ["", " , ", "abc", "5-3", "1-", "-2", "inf", "NaN"] {
            assert_eq!(chapter_ranges(bad), None, "{bad}");
        }
    }
}
