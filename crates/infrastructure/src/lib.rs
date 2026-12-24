//! Infrastructure adapters: PostgreSQL access, migrations and seed data.

pub mod crypto;
pub mod db;
pub mod donations;
pub mod images;
pub mod mailer;
pub mod payments;
pub mod push;
pub mod repos;
pub mod seed;
pub mod sources;
pub mod storage;
pub mod two_factor;

pub use db::{Db, Tx, MIGRATOR};
