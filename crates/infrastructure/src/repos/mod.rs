//! PostgreSQL repositories. Functions accept any executor so they can run on
//! the pool or inside a transaction.

pub mod terms;
pub mod users;
pub mod works;
