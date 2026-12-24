//! Groups that translate: who they are, and the credits of chapters.

use crate::common::{data, error_code, png, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

pub const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const SAVE: &str = "mutation($id: ID, $i: GroupInput!) { saveGroup(id: $id, input: $i) { id slug name description donationUrl links { label url } status } }";
const STATUS: &str = "mutation($id: ID!, $s: GroupStatus!, $n: String! = \"\") { setGroupStatus(id: $id, status: $s, note: $n) { status statusNote } }";
const CREDIT: &str = "mutation($c: [ID!]!, $g: [ID!]!) { creditChapters(chapterIds: $c, groupIds: $g) { id groups { name } } }";
const GROUP: &str = "query($s: String) { group(slug: $s) { name status statusNote workCount chapterCount chapters { totalCount nodes { id groups { name } } } } }";

pub async fn new_group(app: &TestApp, admin: &Session, name: &str) -> String {
    let d = data(
        app.as_user(admin, SAVE, json!({ "i": { "name": name } }))
            .await,
    );
    d["saveGroup"]["id"].as_str().unwrap().to_string()
}

/// Published chapters of the work, in reading order.
pub async fn chapters(app: &TestApp) -> Vec<String> {
    let q = "query($id: ID!) { work(id: $id) { chapters(first: 100) { nodes { id } } } }";
    let d = data(app.gql(q, json!({ "id": WORK })).await);
    d["work"]["chapters"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn groups_are_written_by_who_manages_them(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let input = json!({ "name": " Lua  Cheia ", "description": "Um grupo.", "donationUrl": "https://apoia.se/lua",
        "links": [{ "label": "Discord", "url": "https://discord.gg/lua" }] });

    for who in [None, Some(&editor)] {
        let r = app
            .gql_with(SAVE, json!({ "i": input }), who.map(|s| s.access.as_str()))
            .await;
        assert_ne!(error_code(&r), "", "{r}");
        assert!(r["data"].is_null());
    }
    let g = data(app.as_user(&admin, SAVE, json!({ "i": input })).await)["saveGroup"].clone();
    assert_eq!(
        (g["slug"].as_str(), g["name"].as_str()),
        (Some("lua-cheia"), Some("Lua Cheia"))
    );
    assert_eq!(g["links"][0]["url"], "https://discord.gg/lua");

    // the same name, whatever the case, and addresses that do harm
    let r = app
        .as_user(
            &admin,
            SAVE,
            json!({ "i": { "name": "LUA CHEIA", "slug": "outra" } }),
        )
        .await;
    assert_eq!(error_code(&r), "CONFLICT");
    for url in [
        "javascript:alert(1)",
        "http://site.com",
        "https://known.com@other.com",
    ] {
        let r = app
            .as_user(
                &admin,
                SAVE,
                json!({ "i": { "name": "Outra", "donationUrl": url } }),
            )
            .await;
        assert_eq!(error_code(&r), "BAD_USER_INPUT", "{url}");
    }

    // what is left out is cleared, and the change is in the audit
    let id = g["id"].as_str().unwrap();
    let r = data(
        app.as_user(
            &admin,
            SAVE,
            json!({ "id": id, "i": { "name": "Lua Nova", "slug": "lua-cheia" } }),
        )
        .await,
    );
    assert_eq!(r["saveGroup"]["donationUrl"], Value::Null);
    assert_eq!(r["saveGroup"]["links"], json!([]));
    let logs: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE entity_type = 'group' AND action IN ('group.created', 'group.updated')")
        .fetch_one(&app.pool).await.unwrap();
    assert_eq!(logs, 2);

    let list = data(
        app.gql(
            "{ groups(search: \"lúa\") { totalCount nodes { name } } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(list["groups"]["totalCount"], 1);
    let r = app
        .gql("{ groups(status: SUSPENDED) { totalCount } }", Value::Null)
        .await;
    assert_eq!(error_code(&r), "UNAUTHENTICATED");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn chapters_are_credited_to_groups(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let (a, b) = (
        new_group(&app, &admin, "Grupo A").await,
        new_group(&app, &admin, "Grupo B").await,
    );
    let ch = chapters(&app).await;
    assert!(ch.len() >= 2);

    let r = app
        .as_user(&editor, CREDIT, json!({ "c": [ch[0]], "g": [a] }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    // together, in the order chosen
    let r = data(
        app.as_user(&admin, CREDIT, json!({ "c": [ch[0], ch[1]], "g": [b, a] }))
            .await,
    );
    for c in r["creditChapters"].as_array().unwrap() {
        assert_eq!(
            c["groups"],
            json!([{ "name": "Grupo B" }, { "name": "Grupo A" }])
        );
    }
    // the credits are replaced, not added
    data(
        app.as_user(&admin, CREDIT, json!({ "c": [ch[0]], "g": [a] }))
            .await,
    );
    let page = data(app.gql(GROUP, json!({ "s": "grupo-a" })).await)["group"].clone();
    assert_eq!(
        (page["workCount"].as_i64(), page["chapterCount"].as_i64()),
        (Some(1), Some(2))
    );
    assert_eq!(page["chapters"]["totalCount"], 2);
    let of_b = data(app.gql(GROUP, json!({ "s": "grupo-b" })).await)["group"].clone();
    assert_eq!(of_b["chapterCount"], 1);

    // the work says who, and the catalog finds it
    let q = "query($id: ID!, $g: ID!) { work(id: $id) { groups { name } } works(filter: { groupId: $g }) { nodes { id } } }";
    let d = data(app.gql(q, json!({ "id": WORK, "g": a })).await);
    assert_eq!(
        d["work"]["groups"],
        json!([{ "name": "Grupo A" }, { "name": "Grupo B" }])
    );
    assert_eq!(d["works"]["nodes"], json!([{ "id": WORK }]));

    // drafts don't count for readers
    sqlx::query("UPDATE chapters SET publication_status = 'draft' WHERE id = $1::uuid")
        .bind(&ch[0])
        .execute(&app.pool)
        .await
        .unwrap();
    let page = data(app.gql(GROUP, json!({ "s": "grupo-a" })).await)["group"].clone();
    assert_eq!(page["chapterCount"], 1);

    // a chapter or a group that doesn't exist changes nothing
    let ghost = "0193f000-0000-7000-8000-00000000ffff";
    for v in [
        json!({ "c": [ch[1], ghost], "g": [a] }),
        json!({ "c": [ch[1]], "g": [ghost] }),
    ] {
        assert_eq!(
            error_code(&app.as_user(&admin, CREDIT, v).await),
            "NOT_FOUND"
        );
    }
    let r = app
        .as_user(&admin, CREDIT, json!({ "c": [ch[1]], "g": [a, a] }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_suspended_group_disappears_and_a_closed_one_stays(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let id = new_group(&app, &admin, "Grupo A").await;
    let ch = chapters(&app).await;
    data(
        app.as_user(&admin, CREDIT, json!({ "c": [ch[0]], "g": [id] }))
            .await,
    );

    let r = app
        .as_user(&admin, STATUS, json!({ "id": id, "s": "SUSPENDED" }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT", "it needs a reason");
    data(
        app.as_user(
            &admin,
            STATUS,
            json!({ "id": id, "s": "SUSPENDED", "n": "Envios sem autorização." }),
        )
        .await,
    );
    let q = "query($c: ID!, $g: ID!) { group(id: $g) { name } chapter(id: $c) { groups { name } } groups { totalCount } works(filter: { groupId: $g }) { totalCount } }";
    let vars = json!({ "c": ch[0], "g": id });
    let d = data(app.gql(q, vars.clone()).await);
    assert_eq!(d["group"], Value::Null);
    assert_eq!(d["chapter"]["groups"], json!([]), "the chapter stays");
    assert_eq!(
        (&d["groups"]["totalCount"], &d["works"]["totalCount"]),
        (&json!(0), &json!(0))
    );
    let d = data(app.as_user(&admin, GROUP, json!({ "s": "grupo-a" })).await);
    assert_eq!(d["group"]["statusNote"], "Envios sem autorização.");

    data(
        app.as_user(&admin, STATUS, json!({ "id": id, "s": "CLOSED" }))
            .await,
    );
    let d = data(app.gql(q, vars).await);
    assert_eq!(d["group"]["name"], "Grupo A");
    assert_eq!(d["groups"]["totalCount"], 1);
    // the reason is not for readers
    let d = data(app.gql(GROUP, json!({ "s": "grupo-a" })).await);
    assert_eq!(d["group"]["statusNote"], Value::Null);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_picture_of_a_group(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let id = new_group(&app, &admin, "Grupo A").await;
    let q = "mutation($id: ID!, $f: Upload) { setGroupLogo(id: $id, file: $f) { logo { url width variants { width } } } }";
    let file = || {
        vec![(
            "variables.f".to_string(),
            "logo.png".to_string(),
            png(400, 400),
        )]
    };
    let vars = json!({ "id": id, "f": null });

    let (_, r) = app
        .upload(Some(&editor.access), q, vars.clone(), file())
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    for _ in 0..2 {
        let (_, r) = app
            .upload(Some(&admin.access), q, vars.clone(), file())
            .await;
        assert_eq!(data(r)["setGroupLogo"]["logo"]["width"], 400);
    }
    let live =
        "SELECT count(*) FROM media WHERE storage_key LIKE 'groups/%' AND deleted_at IS NULL";
    let n: i64 = sqlx::query_scalar(live).fetch_one(&app.pool).await.unwrap();
    assert_eq!(n, 1, "the old one is thrown away");
    let r = data(app.as_user(&admin, q, vars).await);
    assert_eq!(r["setGroupLogo"]["logo"], Value::Null);
    let n: i64 = sqlx::query_scalar(live).fetch_one(&app.pool).await.unwrap();
    assert_eq!(n, 0);
}
