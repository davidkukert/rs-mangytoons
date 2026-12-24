//! Application layer: use cases orchestrating domain rules and infrastructure.
//!
//! Every use case is a method on [`App`] that receives the calling [`Actor`],
//! performs authorization, validates input and talks to infrastructure.

pub mod accounts;
pub mod actor;
pub mod ads;
pub mod app;
pub mod audit;
pub mod auth;
pub mod billing;
pub mod cache;
pub mod catalog;
pub mod catalog_admin;
pub mod coins;
pub mod comments;
pub mod content;
pub mod copyright;
pub mod dashboard;
pub mod deliveries;
pub mod discovery;
pub mod donations;
pub mod downloads;
pub mod error;
pub mod groups;
pub mod library;
pub mod notifications;
pub mod pages;
pub mod pagination;
pub mod profiles;
pub mod rate_limit;
pub mod ratings;
pub mod reading_lists;
pub mod reports;
pub mod seed;
mod seed_art;
pub mod share;
pub mod showcase;
pub mod site;
pub mod sources;
pub mod stats;
pub mod system;
pub mod two_factor;
pub mod users;

pub use actor::Actor;
pub use app::{App, Money, Settings};
pub use error::{AppError, AppResult};
pub use pagination::{Page, PageRequest};
