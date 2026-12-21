//! Database schema tests: migrations, relations and constraints.

use domain::catalog::{PublicationStatus, TaxonomyKind};
use infrastructure::{repos, seed, MIGRATOR};
use sqlx::PgPool;
use uuid::Uuid;

async fn insert_work(pool: &PgPool, slug: &str) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO works (slug, title, work_type) VALUES ($1, $2, 'manga') RETURNING id",
    )
    .bind(slug)
    .bind(format!("Title {slug}"))
    .fetch_one(pool)
    .await
}

#[sqlx::test(migrations = false)]
async fn migrations_apply_and_revert(pool: PgPool) {
    MIGRATOR.run(&pool).await.unwrap();
    let tables: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_name IN ('users','works','chapters','pages','reading_progress')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tables, 5);

    MIGRATOR.undo(&pool, 0).await.unwrap();
    let remaining: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_name <> '_sqlx_migrations'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(remaining, 0, "down migrations must drop every table");

    // and can be applied again
    MIGRATOR.run(&pool).await.unwrap();
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn system_roles_and_permissions_exist(pool: PgPool) {
    let admin_perms: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM role_permissions rp JOIN roles r ON r.id = rp.role_id WHERE r.key = 'admin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let all_perms: i64 = sqlx::query_scalar("SELECT count(*) FROM permissions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(admin_perms, all_perms);
    assert_eq!(all_perms as usize, domain::Permission::ALL.len());

    // every permission key in the database is known by the domain
    let keys: Vec<String> = sqlx::query_scalar("SELECT key FROM permissions")
        .fetch_all(&pool)
        .await
        .unwrap();
    for key in keys {
        assert!(
            key.parse::<domain::Permission>().is_ok(),
            "unknown permission {key}"
        );
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn work_slug_unique_only_among_live_rows(pool: PgPool) {
    let first = insert_work(&pool, "same-slug").await.unwrap();
    let dup = insert_work(&pool, "same-slug").await.unwrap_err();
    assert!(infrastructure::db::is_unique_violation(&dup));

    sqlx::query("UPDATE works SET deleted_at = now() WHERE id = $1")
        .bind(first)
        .execute(&pool)
        .await
        .unwrap();
    insert_work(&pool, "same-slug")
        .await
        .expect("slug reusable after soft delete");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn check_constraints_reject_invalid_values(pool: PgPool) {
    let bad_type =
        sqlx::query("INSERT INTO works (slug, title, work_type) VALUES ('x', 'X', 'novel')")
            .execute(&pool)
            .await;
    assert!(bad_type.is_err());

    let bad_slug =
        sqlx::query("INSERT INTO works (slug, title, work_type) VALUES ('Bad Slug', 'X', 'manga')")
            .execute(&pool)
            .await;
    assert!(bad_slug.is_err());

    let bad_status =
        sqlx::query("INSERT INTO users (email, username, display_name, password_hash, status) VALUES ('a@b.co', 'abc', 'A', 'h', 'deleted')")
            .execute(&pool)
            .await;
    assert!(bad_status.is_err());
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn chapters_require_existing_work_and_cascade(pool: PgPool) {
    let orphan = sqlx::query("INSERT INTO chapters (work_id, number, position) VALUES ($1, 1, 1)")
        .bind(Uuid::now_v7())
        .execute(&pool)
        .await;
    assert!(orphan.is_err(), "foreign key must reject unknown work");

    let work = insert_work(&pool, "cascade").await.unwrap();
    sqlx::query("INSERT INTO chapters (work_id, number, position) VALUES ($1, 1, 1)")
        .bind(work)
        .execute(&pool)
        .await
        .unwrap();
    let dup = sqlx::query("INSERT INTO chapters (work_id, number, position) VALUES ($1, 1, 2)")
        .bind(work)
        .execute(&pool)
        .await;
    assert!(
        dup.is_err(),
        "chapter number must be unique per work and language"
    );

    sqlx::query("DELETE FROM works WHERE id = $1")
        .bind(work)
        .execute(&pool)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM chapters WHERE work_id = $1")
        .bind(work)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn seed_is_idempotent_and_maps_to_domain(pool: PgPool) {
    seed::seed_catalog(&pool).await.unwrap();
    seed::seed_catalog(&pool).await.unwrap();

    let genres = repos::terms::list(&pool, TaxonomyKind::Genre, false)
        .await
        .unwrap();
    assert!(genres.len() >= 5);
    let work = repos::works::find_by_slug(&pool, "jardim-de-neon")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(work.publication_status, PublicationStatus::Published);
    assert!(work.is_publicly_visible());
    let draft = repos::works::find_by_slug(&pool, "rascunho-sem-titulo")
        .await
        .unwrap()
        .unwrap();
    assert!(!draft.is_publicly_visible());

    let chapters: i64 = sqlx::query_scalar("SELECT count(*) FROM chapters")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(chapters, 12);
}
