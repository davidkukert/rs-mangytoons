use std::time::Duration;

use sqlx::{migrate::Migrator, postgres::PgPoolOptions, PgPool, Postgres, Transaction};

/// All migrations in `/migrations`, embedded at compile time.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

pub type Db = PgPool;
pub type SqlxError = sqlx::Error;
pub use sqlx::PgExecutor;
pub type PgConnection = sqlx::PgConnection;
pub type Tx<'a> = Transaction<'a, Postgres>;

#[derive(Debug, Clone)]
pub struct DbConfig {
    pub url: String,
    pub max_connections: u32,
}

/// Creates the connection pool. Connections are established lazily so the
/// API can start (and report "not ready") while the database is down.
pub fn connect(cfg: &DbConfig) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(cfg.max_connections)
        .min_connections(0)
        .acquire_timeout(Duration::from_secs(5))
        .idle_timeout(Duration::from_secs(600))
        .connect_lazy(&cfg.url)
}

pub async fn ping(db: &PgPool) -> bool {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(db)
        .await
        .is_ok()
}

pub async fn migrate(db: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    // after a rollback the database has migrations this version does not know;
    // they are backward compatible, and edited ones are still refused
    let mut migrator = Migrator::with_migrations(MIGRATOR.iter().cloned().collect());
    migrator.set_ignore_missing(true);
    migrator.run(db).await
}

/// Reverts migrations down to (and excluding) `target` version; `0` reverts all.
pub async fn migrate_down(db: &PgPool, target: i64) -> Result<(), sqlx::migrate::MigrateError> {
    MIGRATOR.undo(db, target).await
}

/// Returns true for unique-constraint violations.
pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(e) if e.code().as_deref() == Some("23505"))
}

/// Returns the violated constraint name, if any.
pub fn constraint_name(err: &sqlx::Error) -> Option<String> {
    match err {
        sqlx::Error::Database(e) => e.constraint().map(str::to_owned),
        _ => None,
    }
}
