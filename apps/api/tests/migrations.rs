//! Behavior of the `migrate` job.

use sqlx::PgPool;

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn an_older_version_starts_on_a_newer_database(pool: PgPool) {
    // as left behind by a future version, after rolling the application back
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
         VALUES (99990101000000, 'future', true, '\\x00', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    infrastructure::db::migrate(&pool).await.unwrap();

    // an applied migration that was edited is still refused
    sqlx::query("UPDATE _sqlx_migrations SET checksum = '\\x00' WHERE version = 20261222000009")
        .execute(&pool)
        .await
        .unwrap();
    assert!(infrastructure::db::migrate(&pool).await.is_err());
}
