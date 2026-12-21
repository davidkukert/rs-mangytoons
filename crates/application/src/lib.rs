//! Application layer: use cases orchestrating domain rules and infrastructure.
//!
//! Every use case is a method on [`App`] that receives the calling [`Actor`],
//! performs authorization, validates input and talks to infrastructure.

pub mod actor;
pub mod app;
pub mod catalog;
pub mod error;
pub mod pagination;
pub mod seed;
pub mod system;
pub mod users;

pub use actor::Actor;
pub use app::{App, Settings};
pub use error::{AppError, AppResult};
pub use pagination::{Page, PageRequest};
