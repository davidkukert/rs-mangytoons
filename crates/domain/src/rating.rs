//! Reader ratings of a work.

use crate::DomainError;

pub const MIN_SCORE: i32 = 1;
pub const MAX_SCORE: i32 = 10;
/// The public average only shows from this many ratings on (also in the
/// `works.rating_rank` column).
pub const MIN_RATINGS: i64 = 5;

pub fn validate_score(score: i32) -> Result<i16, DomainError> {
    if (MIN_SCORE..=MAX_SCORE).contains(&score) {
        Ok(score as i16)
    } else {
        Err(DomainError::invalid("score", "must be between 1 and 10"))
    }
}

/// Average with one decimal, or `None` without ratings.
pub fn average(sum: i64, count: i64) -> Option<f64> {
    (count > 0).then(|| (sum as f64 / count as f64 * 10.0).round() / 10.0)
}

/// What readers see: nothing until there are enough ratings.
pub fn public_average(sum: i64, count: i64) -> Option<f64> {
    average(sum, count).filter(|_| count >= MIN_RATINGS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_and_averages() {
        assert_eq!(validate_score(1), Ok(1));
        assert_eq!(validate_score(10), Ok(10));
        assert!(validate_score(0).is_err() && validate_score(11).is_err());
        assert_eq!(average(0, 0), None);
        assert_eq!(average(23, 3), Some(7.7));
        assert_eq!(public_average(40, 4), None);
        assert_eq!(public_average(41, 5), Some(8.2));
    }
}
