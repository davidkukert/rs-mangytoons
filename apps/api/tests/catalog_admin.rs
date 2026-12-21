//! Catalog management: CRUD, publication, soft delete, bulk actions, audit.

mod common;

use common::{data, error_code, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const CREATE: &str = "mutation($i: CreateWorkInput!) { createWork(input: $i) { id slug title publicationStatus genres { slug } authors { name } } }";
const FANTASY: &str = "0193f000-0000-7000-8000-000000000105";
const AIKO: &str = "0193f000-0000-7000-8000-000000000401";

async fn audit_actions(app: &TestApp, entity_id: &str) -> Vec<String> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE entity_id = $1::uuid ORDER BY created_at, id",
    )
    .bind(entity_id)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    rows
}

async fn public_slugs(app: &TestApp, search: &str) -> Vec<Value> {
    let d = data(
        app.gql(
            "query($s: String) { works(filter: { search: $s }) { nodes { slug } } }",
            json!({ "s": search }),
        )
        .await,
    );
    d["works"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["slug"].clone())
        .collect()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn editor_creates_updates_and_publishes_work(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;

    let w = data(
        app.as_user(
            &editor,
            CREATE,
            json!({ "i": { "title": "Estrela Cadente", "type": "MANHWA", "altTitles": ["Falling Star"], "genreIds": [FANTASY], "authorIds": [AIKO] } }),
        )
        .await,
    )["createWork"]
        .clone();
    assert_eq!(w["slug"], "estrela-cadente");
    assert_eq!(w["publicationStatus"], "DRAFT");
    assert_eq!(w["genres"][0]["slug"], "fantasia");
    assert_eq!(w["authors"][0]["name"], "Aiko Tanabe");
    let id = w["id"].as_str().unwrap().to_string();

    // drafts are invisible to the public
    assert!(public_slugs(&app, "falling").await.is_empty());

    let upd = "mutation($id: ID!, $i: UpdateWorkInput!) { updateWork(id: $id, input: $i) { synopsis releaseYear genres { slug } } }";
    let d = data(
        app.as_user(&editor, upd, json!({ "id": id, "i": { "synopsis": "Nova sinopse", "releaseYear": 2025, "genreIds": [] } }))
            .await,
    );
    assert_eq!(d["updateWork"]["synopsis"], "Nova sinopse");
    assert_eq!(d["updateWork"]["genres"], json!([]));
    // null clears an optional value
    let d = data(
        app.as_user(
            &editor,
            upd,
            json!({ "id": id, "i": { "releaseYear": null } }),
        )
        .await,
    );
    assert!(d["updateWork"]["releaseYear"].is_null());

    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { publishWork(id: $id) { publishedAt } }",
            json!({ "id": id }),
        )
        .await,
    );
    assert_eq!(
        public_slugs(&app, "falling").await,
        vec![json!("estrela-cadente")]
    );

    let actions = audit_actions(&app, &id).await;
    assert_eq!(
        actions,
        vec![
            "work.created",
            "work.updated",
            "work.updated",
            "work.published"
        ]
    );
    let changes: Value = sqlx::query_scalar(
        "SELECT changes FROM audit_logs WHERE entity_id = $1::uuid AND action = 'work.updated' ORDER BY created_at LIMIT 1",
    )
    .bind(&id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(changes["synopsis"]["after"], "Nova sinopse");
    assert!(
        changes.get("title").is_none(),
        "unchanged fields are not audited"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn validation_and_duplicates(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;

    let res = app
        .as_user(
            &editor,
            CREATE,
            json!({ "i": { "title": "Jardim de Neon", "type": "MANGA" } }),
        )
        .await;
    assert_eq!(
        error_code(&res),
        "CONFLICT",
        "slug derived from an existing title"
    );

    let res = app
        .as_user(&editor, CREATE, json!({ "i": { "title": "X", "type": "MANGA", "genreIds": ["0193f000-0000-7000-8000-000000000999"] } }))
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");
    assert_eq!(
        res["errors"][0]["extensions"]["fields"][0]["field"],
        "genreIds"
    );

    let res = app
        .as_user(&editor, CREATE, json!({ "i": { "title": " ", "type": "MANGA", "originalLanguage": "JAPANESE", "releaseYear": 99 } }))
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");
    assert!(
        res["errors"][0]["extensions"]["fields"]
            .as_array()
            .unwrap()
            .len()
            >= 3
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn only_authorized_users_change_the_catalog(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let reader = app.register("reader").await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let neon = "0193f000-0000-7000-8000-000000000502";
    let input = json!({ "i": { "title": "Hack", "type": "MANGA" } });

    assert_eq!(
        error_code(&app.gql(CREATE, input.clone()).await),
        "UNAUTHENTICATED"
    );
    assert_eq!(
        error_code(&app.as_user(&reader, CREATE, input.clone()).await),
        "FORBIDDEN"
    );
    assert_eq!(
        error_code(&app.as_user(&moderator, CREATE, input).await),
        "FORBIDDEN"
    );
    for m in [
        "deleteWork",
        "archiveWork",
        "publishWork",
        "restoreWork",
        "purgeWork",
    ] {
        let q = if m == "purgeWork" {
            format!("mutation($id: ID!) {{ {m}(id: $id) }}")
        } else {
            format!("mutation($id: ID!) {{ {m}(id: $id) {{ id }} }}")
        };
        assert_eq!(
            error_code(&app.as_user(&reader, &q, json!({ "id": neon })).await),
            "FORBIDDEN",
            "{m}"
        );
    }
    let term = "mutation { createTerm(kind: GENRE, input: { name: \"Terror\" }) { id } }";
    assert_eq!(
        error_code(&app.as_user(&reader, term, json!({})).await),
        "FORBIDDEN"
    );
    let creator = "mutation { createCreator(input: { name: \"Fulano\" }) { id } }";
    assert_eq!(
        error_code(&app.as_user(&reader, creator, json!({})).await),
        "FORBIDDEN"
    );

    // nothing changed
    assert_eq!(public_slugs(&app, "").await.len(), 4);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn soft_delete_restore_archive_and_purge(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let admin = app.user_with_role("admin1", "admin").await;
    let neon = "0193f000-0000-7000-8000-000000000502";
    let v = json!({ "id": neon });

    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { archiveWork(id: $id) { publicationStatus } }",
            v.clone(),
        )
        .await,
    );
    assert!(public_slugs(&app, "neon").await.is_empty());
    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { publishWork(id: $id) { id } }",
            v.clone(),
        )
        .await,
    );

    let del = data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { deleteWork(id: $id) { deletedAt } }",
            v.clone(),
        )
        .await,
    );
    assert!(del["deleteWork"]["deletedAt"].is_string());
    assert!(public_slugs(&app, "neon").await.is_empty());
    assert!(data(
        app.gql("query($id: ID) { work(id: $id) { id } }", v.clone())
            .await
    )["work"]
        .is_null());

    // trash listing for editors
    let trash = data(app.as_user(&editor, "{ works(filter: { onlyDeleted: true, publicationStatuses: [DRAFT, PUBLISHED, ARCHIVED] }) { totalCount } }", json!({})).await);
    assert_eq!(trash["works"]["totalCount"], 1);

    // editing a deleted work is refused
    let upd = "mutation($id: ID!) { updateWork(id: $id, input: { synopsis: \"x\" }) { id } }";
    assert_eq!(
        error_code(&app.as_user(&editor, upd, v.clone()).await),
        "CONFLICT"
    );

    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { restoreWork(id: $id) { deletedAt } }",
            v.clone(),
        )
        .await,
    );
    assert_eq!(public_slugs(&app, "neon").await.len(), 1);

    // purge: editors lack content.purge; only trashed works can be purged
    let purge = "mutation($id: ID!) { purgeWork(id: $id) }";
    assert_eq!(
        error_code(&app.as_user(&editor, purge, v.clone()).await),
        "FORBIDDEN"
    );
    assert_eq!(
        error_code(&app.as_user(&admin, purge, v.clone()).await),
        "CONFLICT"
    );
    data(
        app.as_user(
            &admin,
            "mutation($id: ID!) { deleteWork(id: $id) { id } }",
            v.clone(),
        )
        .await,
    );
    assert_eq!(
        data(app.as_user(&admin, purge, v.clone()).await)["purgeWork"],
        true
    );
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM works WHERE id = $1::uuid")
        .bind(neon)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);

    let actions = audit_actions(&app, neon).await;
    assert_eq!(
        actions,
        vec![
            "work.archived",
            "work.published",
            "work.deleted",
            "work.restored",
            "work.deleted",
            "work.purged"
        ]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn restore_conflicts_when_slug_was_reused(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let lua = "0193f000-0000-7000-8000-000000000504";
    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { deleteWork(id: $id) { id } }",
            json!({ "id": lua }),
        )
        .await,
    );
    data(
        app.as_user(
            &editor,
            CREATE,
            json!({ "i": { "title": "Café na Lua", "type": "MANGA" } }),
        )
        .await,
    );
    let res = app
        .as_user(
            &editor,
            "mutation($id: ID!) { restoreWork(id: $id) { id } }",
            json!({ "id": lua }),
        )
        .await;
    assert_eq!(error_code(&res), "CONFLICT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn bulk_actions_report_per_item(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let ids = json!([
        "0193f000-0000-7000-8000-000000000501",
        "0193f000-0000-7000-8000-000000000502",
        "0193f000-0000-7000-8000-000000000999"
    ]);
    let q = "mutation($ids: [ID!]!) { bulkWorkAction(ids: $ids, action: DELETE) { succeeded failed { id code } } }";
    let d = data(app.as_user(&editor, q, json!({ "ids": ids })).await);
    assert_eq!(
        d["bulkWorkAction"]["succeeded"].as_array().unwrap().len(),
        2
    );
    assert_eq!(d["bulkWorkAction"]["failed"][0]["code"], "NOT_FOUND");
    assert_eq!(public_slugs(&app, "").await.len(), 2);
    let audited: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'work.deleted'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(audited, 2);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn taxonomy_and_creator_management(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;

    let t = data(
        app.as_user(
            &editor,
            "mutation { createTerm(kind: GENRE, input: { name: \"Terror Cósmico\" }) { id slug } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(t["createTerm"]["slug"], "terror-cosmico");
    let id = t["createTerm"]["id"].clone();
    let dup = app
        .as_user(
            &editor,
            "mutation { createTerm(kind: GENRE, input: { name: \"Terror cósmico\" }) { id } }",
            json!({}),
        )
        .await;
    assert_eq!(error_code(&dup), "CONFLICT");

    data(app.as_user(&editor, "mutation($id: ID!) { updateTerm(kind: GENRE, id: $id, input: { description: \"Medo do desconhecido\" }) { description } }", json!({ "id": id })).await);
    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { deleteTerm(kind: GENRE, id: $id) { deletedAt } }",
            json!({ "id": id }),
        )
        .await,
    );
    let genres = data(app.gql("{ genres { slug } }", json!({})).await);
    assert!(!genres["genres"]
        .as_array()
        .unwrap()
        .iter()
        .any(|g| g["slug"] == "terror-cosmico"));
    let all = data(
        app.as_user(
            &editor,
            "{ genres(includeDeleted: true) { slug } }",
            json!({}),
        )
        .await,
    );
    assert!(all["genres"]
        .as_array()
        .unwrap()
        .iter()
        .any(|g| g["slug"] == "terror-cosmico"));
    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { restoreTerm(kind: GENRE, id: $id) { id } }",
            json!({ "id": id }),
        )
        .await,
    );

    let c = data(app.as_user(&editor, "mutation { createCreator(input: { name: \"Rui Sato\", altNames: [\"佐藤\"] }) { id slug altNames } }", json!({})).await);
    assert_eq!(c["createCreator"]["slug"], "rui-sato");
    let list = data(
        app.gql(
            "{ creators(search: \"sato\") { totalCount nodes { name } } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(list["creators"]["totalCount"], 1);

    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_logs WHERE entity_type IN ('genre', 'creator')",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited, 5);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn creators_pagination(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let d = data(app.gql("{ creators(first: 2) { totalCount nodes { name } pageInfo { hasNextPage endCursor } } }", json!({})).await);
    assert_eq!(d["creators"]["totalCount"], 4);
    let after = d["creators"]["pageInfo"]["endCursor"].clone();
    let d2 = data(app.gql("query($a: String) { creators(first: 2, after: $a) { nodes { name } pageInfo { hasNextPage } } }", json!({ "a": after })).await);
    assert_eq!(d2["creators"]["nodes"].as_array().unwrap().len(), 2);
    assert_eq!(d2["creators"]["pageInfo"]["hasNextPage"], false);
    assert_ne!(d["creators"]["nodes"][0], d2["creators"]["nodes"][0]);
}
