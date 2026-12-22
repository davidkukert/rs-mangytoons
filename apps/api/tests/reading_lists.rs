//! Lists of works made by readers.

mod common;

use common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const SAVE: &str =
    "mutation($id: ID, $t: String!) { saveList(id: $id, title: $t) { id title workCount } }";
const SET: &str = "mutation($l: ID!, $w: ID!, $p: Boolean!) { setWorkInList(listId: $l, workId: $w, present: $p) { workCount } }";
const ORDER: &str = "mutation($l: ID!, $w: [ID!]!) { reorderList(id: $l, workIds: $w) { id } }";
const LIST: &str = "query($id: ID!, $f: Int, $a: String) { readingList(id: $id) { title workCount previews { id } works(first: $f, after: $a) { totalCount pageInfo { hasNextPage endCursor } nodes { id } } } }";

async fn works(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("SELECT id::text FROM works WHERE publication_status = 'published' AND deleted_at IS NULL ORDER BY id")
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn create(app: &TestApp, s: &Session, title: &str) -> String {
    data(app.as_user(s, SAVE, json!({ "t": title })).await)["saveList"]["id"]
        .as_str()
        .unwrap()
        .into()
}

async fn set(app: &TestApp, s: &Session, l: &str, w: &str, p: bool) -> Value {
    app.as_user(s, SET, json!({ "l": l, "w": w, "p": p })).await
}

async fn ids(app: &TestApp, s: &Session, l: &str) -> Vec<String> {
    let d = data(app.as_user(s, LIST, json!({ "id": l })).await);
    d["readingList"]["works"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn making_a_list(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let w = works(&app).await;
    assert!(w.len() >= 4);

    assert_eq!(
        error_code(&app.gql(SAVE, json!({ "t": "x" })).await),
        "UNAUTHENTICATED"
    );
    for t in ["  ".to_string(), "a".repeat(81)] {
        let r = app.as_user(&alice, SAVE, json!({ "t": t })).await;
        assert_eq!(error_code(&r), "BAD_USER_INPUT");
    }
    let l = create(&app, &alice, "  Terror   curto ").await;
    for x in &w[..3] {
        data(set(&app, &alice, &l, x, true).await);
    }
    // repeating changes nothing
    let r = data(set(&app, &alice, &l, &w[0], true).await);
    assert_eq!(r["setWorkInList"]["workCount"], 3);
    assert_eq!(ids(&app, &alice, &l).await, w[..3]);

    // unknown works are ignored and the missing one stays at the end
    let order = json!({ "l": l, "w": [w[2], "0193f000-0000-7000-8000-00000000ffff", w[0]] });
    data(app.as_user(&alice, ORDER, order).await);
    let expected = [&w[2], &w[0], &w[1]].map(String::from);
    assert_eq!(ids(&app, &alice, &l).await, expected);

    // in pages
    let p =
        data(app.as_user(&alice, LIST, json!({ "id": l, "f": 2 })).await)["readingList"].clone();
    assert_eq!(p["title"], "Terror curto");
    assert_eq!(p["works"]["totalCount"], 3);
    assert_eq!(p["works"]["pageInfo"]["hasNextPage"], true);
    let a = &p["works"]["pageInfo"]["endCursor"];
    let p = data(
        app.as_user(&alice, LIST, json!({ "id": l, "f": 2, "a": a }))
            .await,
    );
    assert_eq!(p["readingList"]["works"]["nodes"], json!([{ "id": w[1] }]));

    let with = "query($w: ID!) { myListsWith(workId: $w) }";
    let r = data(app.as_user(&alice, with, json!({ "w": w[1] })).await);
    assert_eq!(r["myListsWith"], json!([l]));

    // a work that leaves the catalog disappears, and comes back in its place
    let status = |s: &'static str| {
        sqlx::query("UPDATE works SET publication_status = $2 WHERE id = $1::uuid")
            .bind(w[0].clone())
            .bind(s)
            .execute(&app.pool)
    };
    status("archived").await.unwrap();
    assert_eq!(ids(&app, &alice, &l).await, [w[2].clone(), w[1].clone()]);
    data(set(&app, &alice, &l, &w[1], false).await);
    data(set(&app, &alice, &l, &w[1], true).await);
    assert_eq!(
        error_code(&set(&app, &alice, &l, &w[0], true).await),
        "NOT_FOUND"
    );
    status("published").await.unwrap();
    assert_eq!(ids(&app, &alice, &l).await, expected);

    let del = "mutation($id: ID!) { deleteList(id: $id) }";
    data(app.as_user(&alice, del, json!({ "id": l })).await);
    let r = data(app.as_user(&alice, "{ myLists { id } }", json!({})).await);
    assert_eq!(r["myLists"], json!([]));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_list_belongs_to_its_owner(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let admin = app.user_with_role("chefe", "admin").await;
    let w = works(&app).await;
    let l = create(&app, &alice, "Só minha").await;
    data(set(&app, &alice, &l, &w[0], true).await);

    // not even the team sees a private list
    let seen = data(app.as_user(&admin, LIST, json!({ "id": l })).await);
    assert!(seen["readingList"].is_null());
    let seen = data(app.gql(LIST, json!({ "id": l })).await);
    assert!(seen["readingList"].is_null());
    let r = data(app.as_user(&admin, "{ myLists { id } }", json!({})).await);
    assert_eq!(r["myLists"], json!([]));
    for (q, v) in [
        (SAVE, json!({ "id": l, "t": "x" })),
        (SET, json!({ "l": l, "w": w[1], "p": true })),
        (ORDER, json!({ "l": l, "w": [] })),
        (
            "mutation($id: ID!) { deleteList(id: $id) }",
            json!({ "id": l }),
        ),
    ] {
        assert_eq!(error_code(&app.as_user(&admin, q, v).await), "NOT_FOUND");
    }
    assert_eq!(ids(&app, &alice, &l).await, w[..1]);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn limits_hold_at_the_same_time(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let w = works(&app).await;
    let l = create(&app, &alice, "Primeira").await;

    // the same work and different ones added together: no loss, no repetition
    tokio::join!(
        set(&app, &alice, &l, &w[0], true),
        set(&app, &alice, &l, &w[0], true),
        set(&app, &alice, &l, &w[1], true),
        set(&app, &alice, &l, &w[2], true),
    );
    let mut got = ids(&app, &alice, &l).await;
    got.sort();
    assert_eq!(got, w[..3]);

    sqlx::query("INSERT INTO reading_lists (id, user_id, title) SELECT gen_random_uuid(), user_id, 'x' FROM reading_lists, generate_series(1, 48)")
        .execute(&app.pool)
        .await
        .unwrap();
    let new = || app.as_user(&alice, SAVE, json!({ "t": "nova" }));
    let (a, b, c) = tokio::join!(new(), new(), new());
    let ok = [&a, &b, &c]
        .iter()
        .filter(|r| r["errors"].is_null())
        .count();
    assert_eq!(ok, 1);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM reading_lists")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(n, 50);

    // a full list takes nothing else
    sqlx::query(
        "WITH t AS (INSERT INTO works (id, slug, title, work_type) \
           SELECT gen_random_uuid(), 'extra-' || n, 'Extra', 'manga' FROM generate_series(1, 197) n RETURNING id) \
         INSERT INTO reading_list_works (list_id, work_id, position) SELECT $1::uuid, id, 100 FROM t",
    )
    .bind(&l)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        error_code(&set(&app, &alice, &l, &w[3], true).await),
        "CONFLICT"
    );
}
