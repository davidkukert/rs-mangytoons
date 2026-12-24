//! PostgreSQL repositories. Functions accept any executor so they can run on
//! the pool or inside a transaction.

pub mod accounts;
pub mod ads;
pub mod audit;
pub mod billing;
pub mod calendar;
pub mod coins;
pub mod comments;
pub mod content;
pub mod copyright;
pub mod creators;
pub mod dashboard;
pub mod deliveries;
pub mod downloads;
pub mod groups;
pub mod library;
pub mod notifications;
pub mod pages;
pub mod password_resets;
pub mod profiles;
pub mod ratings;
pub mod reading_lists;
pub mod reports;
pub mod roles;
pub mod security_events;
pub mod sessions;
pub mod share;
pub mod showcase;
pub mod site;
pub mod sources;
pub mod stats;
pub mod terms;
pub mod two_factor;
pub mod users;
pub mod works;
