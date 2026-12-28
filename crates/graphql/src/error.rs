//! Mapping of application errors to GraphQL errors with stable codes.
//!
//! Every error carries `extensions.code`:
//! `BAD_USER_INPUT`, `UNAUTHENTICATED`, `TWO_FACTOR_REQUIRED`, `FORBIDDEN`, `NOT_FOUND`, `CONFLICT`,
//! `RATE_LIMITED`, `UPLOAD_TOO_SLOW`, `INTERNAL_SERVER_ERROR` and `GRAPHQL_VALIDATION_FAILED`
//! (parse/validation errors, added by the HTTP layer).

use application::AppError;
use async_graphql::{Error, ErrorExtensions};

pub type GqlResult<T> = async_graphql::Result<T>;

pub fn to_gql(err: AppError) -> Error {
    match err {
        AppError::Validation(fields) => {
            let value = async_graphql::to_value(&fields).unwrap_or_default();
            Error::new("Invalid input").extend_with(|_, e| {
                e.set("code", "BAD_USER_INPUT");
                e.set("fields", value.clone());
            })
        }
        AppError::Unauthenticated => Error::new("Authentication required")
            .extend_with(|_, e| e.set("code", "UNAUTHENTICATED")),
        AppError::TwoFactorRequired => Error::new("The code of the second step is missing")
            .extend_with(|_, e| e.set("code", "TWO_FACTOR_REQUIRED")),
        AppError::Forbidden => Error::new("You do not have permission to perform this action")
            .extend_with(|_, e| e.set("code", "FORBIDDEN")),
        AppError::NotFound(what) => {
            Error::new(format!("{what} not found")).extend_with(|_, e| e.set("code", "NOT_FOUND"))
        }
        AppError::Conflict(msg) => Error::new(msg).extend_with(|_, e| e.set("code", "CONFLICT")),
        AppError::RateLimited { retry_after_secs } => {
            Error::new("Too many requests").extend_with(|_, e| {
                e.set("code", "RATE_LIMITED");
                e.set("retryAfter", retry_after_secs);
            })
        }
        AppError::UploadTooSlow => {
            Error::new(err.to_string()).extend_with(|_, e| e.set("code", "UPLOAD_TOO_SLOW"))
        }
        AppError::Internal(detail) => {
            // Never leak internals to clients; details are logged.
            tracing::error!(%detail, "internal error");
            Error::new("Internal server error")
                .extend_with(|_, e| e.set("code", "INTERNAL_SERVER_ERROR"))
        }
    }
}

/// Validation error for a single input field.
pub fn invalid(field: &str, message: &str) -> Error {
    to_gql(AppError::validation(field, message))
}

pub trait ResultExt<T> {
    fn gql(self) -> GqlResult<T>;
}

impl<T> ResultExt<T> for Result<T, AppError> {
    fn gql(self) -> GqlResult<T> {
        self.map_err(to_gql)
    }
}
