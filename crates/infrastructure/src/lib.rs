//! Infrastructure adapters: PostgreSQL access, migrations and seed data.

pub mod db;
pub mod repos;
pub mod seed;

pub use db::{Db, Tx, MIGRATOR};
