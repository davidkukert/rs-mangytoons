//! Domain model of the manga platform: entities, enums and pure validation
//! rules. This crate performs no I/O.

#[macro_use]
mod macros;

pub mod ads;
pub mod audit;
pub mod billing;
pub mod catalog;
pub mod comment;
pub mod content;
pub mod copyright;
pub mod error;
pub mod group;
pub mod identity;
pub mod library;
pub mod notification;
pub mod page;
pub mod permission;
pub mod profile;
pub mod rating;
pub mod reading_list;
pub mod report;
pub mod showcase;
pub mod source;
pub mod validation;

pub use error::{DomainError, FieldError};
pub use permission::Permission;

/// Generates a new time-ordered identifier (UUID v7).
pub fn new_id() -> uuid::Uuid {
    uuid::Uuid::now_v7()
}

pub type Timestamp = chrono::DateTime<chrono::Utc>;
