//! Highlights, collections and notices of the home page.

mod common;

use common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const W1: &str = "0193f000-0000-7000-8000-000000000501";
const W2: &str = "0193f000-0000-7000-8000-000000000502";
const DRAFT: &str = "0193f000-0000-7000-8000-000000000505";
const FEATURED: &str = "{ featuredWorks { id } }";
const SET_FEATURED: &str = "mutation($ids: [ID!]!) { setFeaturedWorks(workIds: $ids) { id } }";
const SAVE: &str = "mutation($id: ID, $i: CollectionInput!) { saveCollection(id: $id, input: $i) { id slug title isPublished workCount(includeHidden: true) works(includeHidden: true) { id } } }";
const HOME: &str = "{ collections { id slug workCount works(first: 12) { id } } }";
const NOTICE: &str = "mutation($id: ID, $i: AnnouncementInput!) { saveAnnouncement(id: $id, input: $i) { id message linkUrl linkLabel startsAt endsAt isActive } }";
const NOTICES: &str = "{ announcements { id message } }";

fn ids(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap())
        .collect()
}

async fn setup(pool: PgPool) -> (TestApp, Session) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editora", "editor").await;
    (app, editor)
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn highlights_follow_the_choice_or_popularity(pool: PgPool) {
    let (app, editor) = setup(pool).await;
    let popular = data(
        app.gql(
            "{ works(sort: POPULAR, first: 5) { nodes { id } } }",
            json!({}),
        )
        .await,
    );
    let auto = data(app.gql(FEATURED, json!({})).await);
    assert_eq!(auto["featuredWorks"], popular["works"]["nodes"]);

    let chosen = data(
        app.as_user(&editor, SET_FEATURED, json!({ "ids": [DRAFT, W2, W1, W2] }))
            .await,
    );
    assert_eq!(ids(&chosen["setFeaturedWorks"]), [DRAFT, W2, W1]);
    // readers only get what they can open
    let d = data(app.gql(FEATURED, json!({})).await);
    assert_eq!(ids(&d["featuredWorks"]), [W2, W1]);

    // only unavailable works: automatic again
    data(
        app.as_user(&editor, SET_FEATURED, json!({ "ids": [DRAFT] }))
            .await,
    );
    let d = data(app.gql(FEATURED, json!({})).await);
    assert_eq!(d["featuredWorks"], popular["works"]["nodes"]);

    let unknown = "0193f000-0000-7000-8000-00000000ffff";
    let res = app
        .as_user(&editor, SET_FEATURED, json!({ "ids": [W1, unknown] }))
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn collections_are_ordered_and_hide_what_is_not_public(pool: PgPool) {
    let (app, editor) = setup(pool).await;
    let save = |id: Value, title: &str, published: bool, works: Value| {
        let vars = json!({ "id": id, "i": { "title": title, "isPublished": published, "workIds": works } });
        app.as_user(&editor, SAVE, vars)
    };
    let a = data(save(Value::Null, "Para começar", true, json!([W2, DRAFT, W1])).await)
        ["saveCollection"]
        .clone();
    assert_eq!(a["slug"], "para-comecar");
    assert_eq!(a["workCount"], 3);
    let b =
        data(save(Value::Null, "Terror curto", true, json!([W1])).await)["saveCollection"].clone();
    // a draft, and one with nothing readers can open
    let hidden =
        data(save(Value::Null, "Rascunho", false, json!([W1])).await)["saveCollection"].clone();
    data(save(Value::Null, "Em breve", true, json!([DRAFT])).await);

    let home = data(app.gql(HOME, json!({})).await)["collections"].clone();
    assert_eq!(
        ids(&home),
        [a["id"].as_str().unwrap(), b["id"].as_str().unwrap()]
    );
    assert_eq!(ids(&home[0]["works"]), [W2, W1]);
    assert_eq!(home[0]["workCount"], 2);

    data(
        app.as_user(
            &editor,
            "mutation($ids: [ID!]!) { reorderCollections(ids: $ids) { id } }",
            json!({ "ids": [b["id"]] }),
        )
        .await,
    );
    let home = data(app.gql(HOME, json!({})).await)["collections"].clone();
    assert_eq!(
        ids(&home),
        [b["id"].as_str().unwrap(), a["id"].as_str().unwrap()]
    );

    let by_slug = "query($s: String!) { collection(slug: $s) { title } }";
    let d = data(app.gql(by_slug, json!({ "s": "para-comecar" })).await);
    assert_eq!(d["collection"]["title"], "Para começar");
    let d = data(app.gql(by_slug, json!({ "s": "rascunho" })).await);
    assert!(d["collection"].is_null());
    let d = data(
        app.as_user(&editor, by_slug, json!({ "s": "rascunho" }))
            .await,
    );
    assert_eq!(d["collection"]["title"], "Rascunho");

    // renaming keeps the address; taking another one's is refused
    let d = data(save(a["id"].clone(), "Comece aqui", true, json!([W1])).await);
    assert_eq!(d["saveCollection"]["slug"], "para-comecar");
    assert_eq!(ids(&d["saveCollection"]["works"]), [W1]);
    assert_eq!(
        error_code(&save(Value::Null, "Terror curto", true, json!([])).await),
        "CONFLICT"
    );

    // deleting the list keeps the works, and leaves a trace
    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { deleteCollection(id: $id) }",
            json!({ "id": hidden["id"] }),
        )
        .await,
    );
    assert_eq!(
        data(app.gql(FEATURED, json!({})).await)["featuredWorks"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let actions: Vec<String> = sqlx::query_scalar("SELECT action FROM audit_logs WHERE entity_type = 'collection' AND entity_id = $1::uuid ORDER BY created_at, id")
        .bind(hidden["id"].as_str().unwrap())
        .fetch_all(&app.pool)
        .await
        .unwrap();
    assert_eq!(actions, ["collection.created", "collection.deleted"]);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn notices_show_only_in_their_time(pool: PgPool) {
    let (app, editor) = setup(pool).await;
    let at = |h: i64| (chrono::Utc::now() + chrono::Duration::hours(h)).to_rfc3339();
    let save = |id: Value, mut i: Value| {
        i["tone"] = json!("INFO");
        app.as_user(&editor, NOTICE, json!({ "id": id, "i": i }))
    };
    let now = data(
        save(
            Value::Null,
            json!({ "message": " Novidades! ", "linkUrl": "/catalogo", "linkLabel": "Ver" }),
        )
        .await,
    )["saveAnnouncement"]
        .clone();
    assert_eq!(now["message"], "Novidades!");
    assert_eq!(now["isActive"], true);
    data(
        save(
            Value::Null,
            json!({ "message": "Futuro", "startsAt": at(1) }),
        )
        .await,
    );
    data(
        save(
            Value::Null,
            json!({ "message": "Passado", "startsAt": at(-2), "endsAt": at(-1) }),
        )
        .await,
    );

    let d = data(app.gql(NOTICES, json!({})).await);
    assert_eq!(ids(&d["announcements"]), [now["id"].as_str().unwrap()]);
    let all = "{ announcements(all: true) { id } }";
    assert_eq!(
        error_code(&app.gql(all, json!({})).await),
        "UNAUTHENTICATED"
    );
    let d = data(app.as_user(&editor, all, json!({})).await);
    assert_eq!(d["announcements"].as_array().unwrap().len(), 3);

    for bad in [
        json!({ "message": "  " }),
        json!({ "message": "x", "startsAt": at(2), "endsAt": at(1) }),
        json!({ "message": "x", "linkUrl": "javascript:alert(1)", "linkLabel": "y" }),
        json!({ "message": "x", "linkUrl": "//evil.example", "linkLabel": "y" }),
        json!({ "message": "x", "linkUrl": "/catalogo" }),
    ] {
        assert_eq!(
            error_code(&save(Value::Null, bad.clone()).await),
            "BAD_USER_INPUT",
            "{bad}"
        );
    }

    // ending it now takes it off the site
    let start = now["startsAt"].clone();
    let end = chrono::Utc::now().to_rfc3339();
    data(
        save(
            now["id"].clone(),
            json!({ "message": "Novidades!", "startsAt": start, "endsAt": end }),
        )
        .await,
    );
    let d = data(app.gql(NOTICES, json!({})).await);
    assert!(d["announcements"].as_array().unwrap().is_empty());
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn requires_the_showcase_permission(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let reader = app.register("leitora").await;
    let calls = [
        ("{ featuredSelection { id } }", json!({})),
        ("{ collections(includeHidden: true) { id } }", json!({})),
        ("{ announcements(all: true) { id } }", json!({})),
        (SET_FEATURED, json!({ "ids": [] })),
        (SAVE, json!({ "i": { "title": "X", "workIds": [] } })),
        (
            "mutation($id: ID!) { deleteCollection(id: $id) }",
            json!({ "id": W1 }),
        ),
        ("mutation { reorderCollections(ids: []) { id } }", json!({})),
        (NOTICE, json!({ "i": { "message": "x", "tone": "INFO" } })),
        (
            "mutation($id: ID!) { deleteAnnouncement(id: $id) }",
            json!({ "id": W1 }),
        ),
    ];
    for (q, vars) in calls {
        assert_eq!(
            error_code(&app.gql(q, vars.clone()).await),
            "UNAUTHENTICATED",
            "{q}"
        );
        for s in [&reader, &moderator] {
            assert_eq!(
                error_code(&app.as_user(s, q, vars.clone()).await),
                "FORBIDDEN",
                "{q}"
            );
        }
    }
}

/// Several people editing at once: no duplicated positions, no lost limits.
#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn concurrent_edits_stay_consistent(pool: PgPool) {
    let (app, editor) = setup(pool).await;
    let (app, editor) = (std::sync::Arc::new(app), std::sync::Arc::new(editor));
    let mut creates = tokio::task::JoinSet::new();
    let mut features = tokio::task::JoinSet::new();
    for i in 0..60 {
        let (app, editor) = (app.clone(), editor.clone());
        creates.spawn(async move {
            let vars = json!({ "i": { "title": format!("Lista {i}"), "isPublished": true, "workIds": [W1, W2] } });
            app.as_user(&editor, SAVE, vars).await
        });
    }
    for i in 0..20 {
        let (app, editor) = (app.clone(), editor.clone());
        features.spawn(async move {
            let list = if i % 2 == 0 {
                json!([W1, W2])
            } else {
                json!([W2, W1])
            };
            app.as_user(&editor, SET_FEATURED, json!({ "ids": list }))
                .await
        });
    }
    let created = creates.join_all().await;
    let ok = created.iter().filter(|r| r.get("errors").is_none()).count();
    assert_eq!(ok, 50);
    for r in features.join_all().await {
        assert!(r.get("errors").is_none(), "{r}");
    }
    let (n, positions): (i64, i64) =
        sqlx::query_as("SELECT count(*), count(DISTINCT position) FROM collections")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!((n, positions), (50, 50));
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM featured_works")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
}
