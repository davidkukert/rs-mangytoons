//! The integration tests of the API, in one program: 22 of them took long to
//! link and some 100 MB each. One file per subject; run one with
//! `cargo test -p api --test all <file>::`.

// the merged resolvers of the schema nest deeper than the default
#![recursion_limit = "256"]

mod ads;
mod common;

mod account;
mod auth;
mod billing;
mod catalog_admin;
mod comments;
mod content;
mod copyright;
mod dashboard;
mod deliveries;
mod discovery;
mod donations;
mod downloads;
mod graphql_foundation;
mod groups;
mod health;
mod library;
mod migrations;
mod notifications;
mod pages;
mod profiles;
mod ratings;
mod reading_lists;
mod reports;
mod scheduling;
mod security;
mod share;
mod shared_lists;
mod showcase;
mod site;
mod sources;
mod stats;
mod two_factor;
