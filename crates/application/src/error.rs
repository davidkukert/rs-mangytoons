use domain::{DomainError, FieldError};

/// Errors returned by use cases. The GraphQL layer maps each variant to a
/// stable error code (see docs/api/errors.md).
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("validation failed")]
    Validation(Vec<FieldError>),
    #[error("authentication required")]
    Unauthenticated,
    /// The password is right; the code of the second step is missing.
    #[error("two-step code required")]
    TwoFactorRequired,
    #[error("not allowed")]
    Forbidden,
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("too many requests, retry in {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
    /// The images take too long to convert: nothing was kept, and fewer at a
    /// time would do.
    #[error("the images take too long to convert; send fewer at a time")]
    UploadTooSlow,
    #[error("internal error")]
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn validation(field: &str, message: &str) -> Self {
        AppError::Validation(vec![FieldError {
            field: field.into(),
            message: message.into(),
        }])
    }

    pub fn internal(err: impl std::fmt::Display) -> Self {
        AppError::Internal(err.to_string())
    }
}

impl From<DomainError> for AppError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::Validation(errors) => AppError::Validation(errors),
        }
    }
}

impl From<sqlx_error::Error> for AppError {
    fn from(err: sqlx_error::Error) -> Self {
        if infrastructure::db::is_unique_violation(&err) {
            let what = infrastructure::db::constraint_name(&err).unwrap_or_default();
            return AppError::Conflict(format!("duplicate value ({what})"));
        }
        if let Some("works_taken_down" | "chapters_taken_down") =
            infrastructure::db::constraint_name(&err).as_deref()
        {
            return AppError::Conflict("taken down for copyright".into());
        }
        tracing::error!(error = %err, "database error");
        AppError::Internal(err.to_string())
    }
}

/// Re-export so the application crate does not name `sqlx` directly.
mod sqlx_error {
    pub use infrastructure::db::SqlxError as Error;
}
