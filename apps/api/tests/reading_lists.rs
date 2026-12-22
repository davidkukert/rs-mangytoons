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

// ----- public lists ---------------------------------------------------------------

async fn publish(app: &TestApp, s: &Session, id: &str, public: bool) -> Value {
    let q = "mutation($id: ID!, $p: Boolean!) { setListPublic(id: $id, public: $p) { state } }";
    app.as_user(s, q, json!({ "id": id, "p": public })).await
}

async fn state(app: &TestApp, s: &Session, id: &str) -> Value {
    let q = "query($id: ID!) { readingList(id: $id) { state } }";
    data(app.as_user(s, q, json!({ "id": id })).await)["readingList"]["state"].clone()
}

/// The list as someone without an account sees it.
async fn seen(app: &TestApp, id: &str) -> Value {
    let q = "query($id: ID!) { readingList(id: $id) { title owner mine state } }";
    data(app.gql(q, json!({ "id": id })).await)["readingList"].clone()
}

async fn rename(app: &TestApp, s: &Session, id: &str, title: &str) -> Value {
    app.as_user(s, SAVE, json!({ "id": id, "t": title })).await
}

async fn flag(app: &TestApp, s: &Session, id: &str) -> Value {
    let q = "mutation($id: ID!) { reportList(id: $id, reason: OFFENSIVE) }";
    app.as_user(s, q, json!({ "id": id })).await
}

async fn queue(app: &TestApp, s: &Session, status: &str) -> Vec<Value> {
    let q = "query($s: CommentQueueStatus!) { pendingListCount listQueue(status: $s) { totalCount nodes { id version title words awaitsApproval hidden reports { reason count } author { username suspended } } } }";
    let d = data(app.as_user(s, q, json!({ "s": status })).await);
    let nodes = d["listQueue"]["nodes"].as_array().unwrap().clone();
    assert_eq!(d["listQueue"]["totalCount"], nodes.len());
    nodes
}

async fn decide(app: &TestApp, s: &Session, id: &str, version: i64, d: &str) -> Value {
    let q = "mutation($id: ID!, $v: Int!, $d: ListDecision!) { moderateList(id: $id, version: $v, decision: $d) }";
    app.as_user(s, q, json!({ "id": id, "v": version, "d": d }))
        .await
}

async fn ban(app: &TestApp, s: &Session, word: &str) {
    let q = "mutation($w: String!) { addBannedWord(word: $w) { enabled } }";
    data(app.as_user(s, q, json!({ "w": word })).await);
}

async fn notices(app: &TestApp, s: &Session) -> Vec<Value> {
    let q = "{ unreadNotificationCount myNotifications { nodes { id kind readAt list { title } work { id } chapter { id } } } }";
    let d = data(app.as_user(s, q, json!({})).await);
    d["myNotifications"]["nodes"].as_array().unwrap().clone()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn publishing_and_reporting(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let l = create(&app, &alice, "Terror curto").await;

    assert_eq!(state(&app, &alice, &l).await, "PRIVATE");
    assert_eq!(
        error_code(&publish(&app, &bruno, &l, true).await),
        "NOT_FOUND"
    );
    // a private list can't be reported nor moderated: it does not exist
    assert_eq!(error_code(&flag(&app, &bruno, &l).await), "NOT_FOUND");
    let r = decide(&app, &moderator, &l, 1, "HIDE").await;
    assert_eq!(error_code(&r), "NOT_FOUND");

    data(publish(&app, &alice, &l, true).await);
    let s = seen(&app, &l).await;
    assert_eq!(s["title"], "Terror curto");
    assert_eq!((&s["mine"], &s["state"]), (&json!(false), &Value::Null));
    assert!(s["owner"].is_string());
    // public to read, not to change
    assert_eq!(
        error_code(&rename(&app, &bruno, &l, "x").await),
        "NOT_FOUND"
    );

    // reported: stays up, once per person, until someone decides
    assert_eq!(error_code(&flag(&app, &alice, &l).await), "BAD_USER_INPUT");
    data(flag(&app, &bruno, &l).await);
    data(flag(&app, &bruno, &l).await);
    assert_eq!(seen(&app, &l).await["title"], "Terror curto");
    let q = queue(&app, &moderator, "PENDING").await;
    assert_eq!(
        q[0]["reports"],
        json!([{ "reason": "OFFENSIVE", "count": 1 }])
    );
    assert_eq!(q[0]["awaitsApproval"], false);
    // there is nothing to refuse: it is published
    let r = decide(&app, &moderator, &l, 1, "REFUSE").await;
    assert_eq!(error_code(&r), "CONFLICT");
    data(decide(&app, &moderator, &l, 1, "APPROVE").await);
    assert!(queue(&app, &moderator, "PENDING").await.is_empty());
    assert!(notices(&app, &alice).await.is_empty());

    // the same texts are not reported twice; new ones are
    data(flag(&app, &bruno, &l).await);
    assert!(queue(&app, &moderator, "PENDING").await.is_empty());
    data(rename(&app, &alice, &l, "Outro nome").await);
    data(flag(&app, &bruno, &l).await);
    // the moderator read the old texts
    let r = decide(&app, &moderator, &l, 1, "HIDE").await;
    assert_eq!(error_code(&r), "CONFLICT");
    data(decide(&app, &moderator, &l, 2, "HIDE").await);
    assert!(seen(&app, &l).await.is_null());
    assert_eq!(state(&app, &alice, &l).await, "HIDDEN");
    // publishing again does not go around it
    data(publish(&app, &alice, &l, false).await);
    data(publish(&app, &alice, &l, true).await);
    data(rename(&app, &alice, &l, "Mais um nome").await);
    assert!(seen(&app, &l).await.is_null());
    assert_eq!(queue(&app, &moderator, "HIDDEN").await.len(), 1);
    data(decide(&app, &moderator, &l, 3, "RESTORE").await);
    assert_eq!(seen(&app, &l).await["title"], "Mais um nome");

    let n = notices(&app, &alice).await;
    let kinds: Vec<_> = n.iter().map(|x| x["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["LIST_RESTORED", "LIST_HIDDEN"]);
    assert_eq!(n[0]["list"]["title"], "Mais um nome");
    assert!(n[0]["work"].is_null() && n[0]["chapter"].is_null());
    let read = "mutation($i: [ID!]!) { markNotificationsRead(ids: $i) }";
    let r = data(
        app.as_user(&bruno, read, json!({ "i": [n[0]["id"]] }))
            .await,
    );
    assert_eq!(r["markNotificationsRead"], 0);
    let r = data(
        app.as_user(&alice, read, json!({ "i": [n[0]["id"]] }))
            .await,
    );
    assert_eq!(r["markNotificationsRead"], 1);

    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE entity_type = 'reading_list' ORDER BY created_at",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(actions, ["list.approved", "list.hidden", "list.restored"]);

    // a banned account takes its lists with it
    sqlx::query("UPDATE users SET status = 'banned' WHERE username = 'alice'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert!(seen(&app, &l).await.is_null());
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn banned_words_wait_for_approval(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let editor = app.user_with_role("editora", "editor").await;
    ban(&app, &moderator, "pântano").await;
    let l = create(&app, &alice, "O PANTANO!").await;
    // private: nobody has to look at it
    assert!(queue(&app, &moderator, "PENDING").await.is_empty());

    let r = data(publish(&app, &alice, &l, true).await);
    assert_eq!(r["setListPublic"]["state"], "IN_REVIEW");
    assert!(seen(&app, &l).await.is_null());
    let q = queue(&app, &moderator, "PENDING").await;
    assert_eq!(q[0]["words"], json!(["pântano"]));
    assert_eq!(q[0]["awaitsApproval"], true);
    let denied = decide(&app, &editor, &l, 1, "APPROVE").await;
    assert_eq!(error_code(&denied), "FORBIDDEN");

    // refused: private again, and fixing the name is enough
    data(decide(&app, &moderator, &l, 1, "REFUSE").await);
    assert_eq!(state(&app, &alice, &l).await, "REFUSED");
    data(rename(&app, &alice, &l, "O lago").await);
    data(publish(&app, &alice, &l, true).await);
    assert_eq!(state(&app, &alice, &l).await, "PUBLIC");

    // an edit takes a public list out until someone approves it
    data(rename(&app, &alice, &l, "O pântano").await);
    assert_eq!(state(&app, &alice, &l).await, "IN_REVIEW");
    assert!(seen(&app, &l).await.is_null());
    // giving up leaves the queue
    data(publish(&app, &alice, &l, false).await);
    assert!(queue(&app, &moderator, "PENDING").await.is_empty());
    data(publish(&app, &alice, &l, true).await);
    data(decide(&app, &moderator, &l, 3, "APPROVE").await);
    assert_eq!(seen(&app, &l).await["title"], "O pântano");
    // approved texts stay approved, new ones don't
    data(publish(&app, &alice, &l, false).await);
    data(publish(&app, &alice, &l, true).await);
    assert_eq!(state(&app, &alice, &l).await, "PUBLIC");
    data(rename(&app, &alice, &l, "O outro pântano").await);
    assert_eq!(state(&app, &alice, &l).await, "IN_REVIEW");
    let kinds: Vec<_> = notices(&app, &alice)
        .await
        .iter()
        .map(|n| n["kind"].clone())
        .collect();
    assert_eq!(kinds, ["LIST_APPROVED", "LIST_REFUSED"]);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn who_cannot_publish(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let up = create(&app, &alice, "Pública").await;
    let down = create(&app, &alice, "Privada").await;
    data(publish(&app, &alice, &up, true).await);

    let on = "mutation($e: Boolean!) { setPublicListsEnabled(enabled: $e) }";
    let denied = app.as_user(&alice, on, json!({ "e": false })).await;
    assert_eq!(error_code(&denied), "FORBIDDEN");
    data(app.as_user(&moderator, on, json!({ "e": false })).await);
    assert!(seen(&app, &up).await.is_null());
    assert_eq!(
        error_code(&publish(&app, &alice, &down, true).await),
        "CONFLICT"
    );
    data(app.as_user(&moderator, on, json!({ "e": true })).await);
    assert_eq!(seen(&app, &up).await["title"], "Pública");

    let id: String = sqlx::query_scalar("SELECT id::text FROM users WHERE username = 'alice'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let q = "mutation($u: ID!) { suspendCommenter(userId: $u, days: 1) }";
    data(app.as_user(&moderator, q, json!({ "u": id })).await);
    for r in [
        publish(&app, &alice, &down, true).await,
        rename(&app, &alice, &up, "Outro").await,
    ] {
        assert_eq!(error_code(&r), "FORBIDDEN");
    }
    // private ones are still theirs to change, and a public one can be taken back
    data(rename(&app, &alice, &down, "Outro").await);
    data(publish(&app, &alice, &up, false).await);
    assert!(seen(&app, &up).await.is_null());
}

// ----- finding and liking ----------------------------------------------------------

async fn found(app: &TestApp, vars: Value) -> Vec<String> {
    let q = "query($q: String, $w: ID, $s: PublicListSort! = RECENT, $f: Int, $a: String) { publicLists(search: $q, workId: $w, sort: $s, first: $f, after: $a) { totalCount pageInfo { endCursor } nodes { title } } }";
    let d = data(app.gql(q, vars).await);
    d["publicLists"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["title"].as_str().unwrap().to_string())
        .collect()
}

async fn like(app: &TestApp, s: &Session, id: &str, on: bool) -> Value {
    let q =
        "mutation($id: ID!, $l: Boolean!) { setListLiked(id: $id, liked: $l) { likeCount liked } }";
    app.as_user(s, q, json!({ "id": id, "l": on })).await
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn finding_and_liking(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let carla = app.register("carla").await;
    let w = works(&app).await;
    let mut ids = Vec::new();
    for title in ["Ação & Pântano", "Comédia", "Vazia", "Privada"] {
        let id = create(&app, &alice, title).await;
        if title != "Vazia" {
            data(set(&app, &alice, &id, &w[0], true).await);
        }
        if title != "Privada" {
            data(publish(&app, &alice, &id, true).await);
        }
        ids.push(id);
    }
    data(set(&app, &alice, &ids[1], &w[1], true).await);

    // only public ones with something to read
    assert_eq!(found(&app, json!({})).await, ["Comédia", "Ação & Pântano"]);
    assert_eq!(
        found(&app, json!({ "q": "acao pantano" })).await,
        ["Ação & Pântano"]
    );
    assert!(found(&app, json!({ "q": "100%" })).await.is_empty());
    assert_eq!(found(&app, json!({ "w": w[1] })).await, ["Comédia"]);

    // two people at once; repeating adds nothing
    let (a, b) = tokio::join!(
        like(&app, &bruno, &ids[0], true),
        like(&app, &carla, &ids[0], true)
    );
    data(a);
    data(b);
    let r = data(like(&app, &bruno, &ids[0], true).await);
    assert_eq!(r["setListLiked"], json!({ "likeCount": 2, "liked": true }));
    assert_eq!(
        found(&app, json!({ "s": "MOST_LIKED" })).await,
        ["Ação & Pântano", "Comédia"]
    );
    for sort in ["RECENT", "MOST_LIKED"] {
        let q = "query($s: PublicListSort!, $a: String) { publicLists(sort: $s, first: 1, after: $a) { totalCount pageInfo { hasNextPage endCursor } nodes { title } } }";
        let one = data(app.gql(q, json!({ "s": sort })).await)["publicLists"].clone();
        assert_eq!(
            (&one["totalCount"], &one["pageInfo"]["hasNextPage"]),
            (&json!(2), &json!(true))
        );
        let next = json!({ "s": sort, "a": one["pageInfo"]["endCursor"] });
        let two = data(app.gql(q, next).await)["publicLists"].clone();
        assert_ne!(one["nodes"], two["nodes"]);
        assert_eq!(two["pageInfo"]["hasNextPage"], false);
    }

    // not one's own, nor what can't be seen
    assert_eq!(
        error_code(&like(&app, &alice, &ids[0], true).await),
        "BAD_USER_INPUT"
    );
    assert_eq!(
        error_code(&like(&app, &bruno, &ids[3], true).await),
        "NOT_FOUND"
    );
    let mine = "{ myLikedLists { totalCount nodes { title } } }";
    let liked = data(app.as_user(&bruno, mine, json!({})).await);
    assert_eq!(liked["myLikedLists"]["totalCount"], 1);
    data(publish(&app, &alice, &ids[0], false).await);
    let liked = data(app.as_user(&bruno, mine, json!({})).await);
    assert_eq!(
        liked["myLikedLists"],
        json!({ "totalCount": 0, "nodes": [] })
    );
    data(publish(&app, &alice, &ids[0], true).await);
    let r = data(like(&app, &bruno, &ids[0], false).await);
    assert_eq!(r["setListLiked"], json!({ "likeCount": 1, "liked": false }));
    // publishing again is not a way back to the top
    assert_eq!(found(&app, json!({})).await[0], "Comédia");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_list_becomes_a_collection(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let editor = app.user_with_role("editora", "editor").await;
    let w = works(&app).await;
    let l = create(&app, &alice, "Terror curto").await;
    data(set(&app, &alice, &l, &w[1], true).await);
    data(set(&app, &alice, &l, &w[0], true).await);

    let q = "mutation($l: ID!) { copyListToCollection(listId: $l) { id slug isPublished credit works { id } } }";
    let private = app.as_user(&editor, q, json!({ "l": l })).await;
    assert_eq!(error_code(&private), "NOT_FOUND");
    data(publish(&app, &alice, &l, true).await);
    let denied = app.as_user(&moderator, q, json!({ "l": l })).await;
    assert_eq!(error_code(&denied), "FORBIDDEN");
    let c = data(app.as_user(&editor, q, json!({ "l": l })).await)["copyListToCollection"].clone();
    assert_eq!(
        (&c["slug"], &c["isPublished"]),
        (&json!("terror-curto"), &json!(false))
    );
    assert_eq!(c["works"], json!([{ "id": w[1] }, { "id": w[0] }]));
    let name = c["credit"].clone();
    assert!(name.is_string());
    let again = data(app.as_user(&editor, q, json!({ "l": l })).await);
    assert_eq!(again["copyListToCollection"]["slug"], "terror-curto-2");

    // editing keeps the credit, and the collection stands on its own
    let save = "mutation($id: ID!, $i: CollectionInput!) { saveCollection(id: $id, input: $i) { credit } }";
    let input = json!({ "title": "Terror", "isPublished": true, "workIds": [w[0]] });
    let r = data(
        app.as_user(&editor, save, json!({ "id": c["id"], "i": input }))
            .await,
    );
    assert_eq!(r["saveCollection"]["credit"], name);
    data(
        app.as_user(
            &alice,
            "mutation($id: ID!) { deleteList(id: $id) }",
            json!({ "id": l }),
        )
        .await,
    );
    let in_work = "query($w: ID!) { collections(workId: $w) { title credit } }";
    let r = data(app.gql(in_work, json!({ "w": w[0] })).await);
    assert_eq!(
        r["collections"],
        json!([{ "title": "Terror", "credit": name }])
    );
    let r = data(app.gql(in_work, json!({ "w": w[1] })).await);
    assert_eq!(r["collections"], json!([]));
}
