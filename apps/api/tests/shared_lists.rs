//! Lists edited by a group, and comments on public lists.

mod common;

use common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

async fn works(app: &TestApp, n: i64) -> Vec<String> {
    sqlx::query_scalar("SELECT id::text FROM works WHERE publication_status = 'published' AND deleted_at IS NULL ORDER BY id LIMIT $1")
        .bind(n)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn create(app: &TestApp, s: &Session, title: &str) -> String {
    let q = "mutation($t: String!) { saveList(title: $t) { id } }";
    data(app.as_user(s, q, json!({ "t": title })).await)["saveList"]["id"]
        .as_str()
        .unwrap()
        .into()
}

async fn set(app: &TestApp, s: &Session, l: &str, w: &str, p: bool) -> Value {
    let q = "mutation($l: ID!, $w: ID!, $p: Boolean!) { setWorkInList(listId: $l, workId: $w, present: $p) { workCount } }";
    app.as_user(s, q, json!({ "l": l, "w": w, "p": p })).await
}

async fn publish(app: &TestApp, s: &Session, id: &str, on: bool) -> Value {
    let q = "mutation($id: ID!, $p: Boolean!) { setListPublic(id: $id, public: $p) { state } }";
    app.as_user(s, q, json!({ "id": id, "p": on })).await
}

async fn invite(app: &TestApp, s: &Session, l: &str) -> Value {
    let q = "mutation($id: ID!) { createListInvite(id: $id) { token expiresAt } }";
    app.as_user(s, q, json!({ "id": l })).await
}

async fn token(app: &TestApp, s: &Session, l: &str) -> String {
    data(invite(app, s, l).await)["createListInvite"]["token"]
        .as_str()
        .unwrap()
        .into()
}

async fn join(app: &TestApp, s: &Session, token: &str) -> Value {
    let q = "mutation($t: String!) { joinList(token: $t) { id canEdit } }";
    app.as_user(s, q, json!({ "t": token })).await
}

async fn see(app: &TestApp, s: Option<&Session>, l: &str) -> Value {
    let q = "query($id: ID!) { readingList(id: $id) { mine canEdit inviteExpiresAt workCount members { id name me } } }";
    let v = json!({ "id": l });
    let r = match s {
        Some(s) => app.as_user(s, q, v).await,
        None => app.gql(q, v).await,
    };
    data(r)["readingList"].clone()
}

async fn remove(app: &TestApp, s: &Session, member: &Value) -> Value {
    let q = "mutation($id: ID!) { removeListMember(id: $id) }";
    app.as_user(s, q, json!({ "id": member })).await
}

async fn block(app: &TestApp, s: &Session, person: Value) {
    let q = "mutation($p: PersonInput!) { setBlocked(person: $p, blocked: true) }";
    data(app.as_user(s, q, json!({ "p": person })).await);
}

async fn say(app: &TestApp, s: &Session, l: &str, parent: Option<&Value>, body: &str) -> Value {
    let q = "mutation($i: CommentInput!) { addComment(input: $i) { id } }";
    let i = json!({ "listId": l, "parentId": parent, "body": body });
    app.as_user(s, q, json!({ "i": i })).await
}

async fn talk(app: &TestApp, s: Option<&Session>, l: &str) -> Value {
    let q = "query($l: ID!) { commentSpace(listId: $l) { enabled count } comments(listId: $l) { nodes { id body } } }";
    let v = json!({ "l": l });
    match s {
        Some(s) => app.as_user(s, q, v).await,
        None => app.gql(q, v).await,
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn inviting_people(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let carla = app.register("carla").await;
    let w = works(&app, 2).await;
    let l = create(&app, &alice, "Clube do terror").await;
    data(set(&app, &alice, &l, &w[0], true).await);

    // only the owner makes links, and the database never has them
    assert_eq!(error_code(&invite(&app, &bruno, &l).await), "NOT_FOUND");
    let old = token(&app, &alice, &l).await;
    let t = token(&app, &alice, &l).await;
    let kept: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM list_invites WHERE position($1 IN encode(token_hash, 'escape')) = 0",
    )
    .bind(&t)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(kept, 1);
    // a new one cancels the other
    assert_eq!(error_code(&join(&app, &bruno, &old).await), "NOT_FOUND");

    let q = "query($t: String!) { listInvitation(token: $t) { listId title owner joined } }";
    let d = data(app.gql(q, json!({ "t": t })).await);
    assert_eq!(d["listInvitation"]["title"], "Clube do terror");
    assert_eq!(d["listInvitation"]["joined"], false);
    assert!(data(app.gql(q, json!({ "t": old })).await)["listInvitation"].is_null());
    // the link alone doesn't show the list
    assert!(see(&app, Some(&bruno), &l).await.is_null());
    assert_eq!(
        error_code(&set(&app, &bruno, &l, &w[1], true).await),
        "NOT_FOUND"
    );

    // joining twice is the same as once
    for _ in 0..2 {
        let d = data(join(&app, &bruno, &t).await);
        assert_eq!(d["joinList"], json!({ "id": l, "canEdit": true }));
    }
    data(join(&app, &alice, &t).await);
    let d = see(&app, Some(&bruno), &l).await;
    assert_eq!(d["mine"], false);
    assert_eq!(d["canEdit"], true);
    assert!(d["inviteExpiresAt"].is_null());
    assert_eq!(d["members"].as_array().unwrap().len(), 1);
    assert_eq!(d["members"][0]["me"], true);
    assert!(!see(&app, Some(&alice), &l).await["inviteExpiresAt"].is_null());
    data(set(&app, &bruno, &l, &w[1], true).await);
    let d = data(
        app.as_user(&bruno, "query($w: ID!) { mySharedLists { id workCount } myLists { id } myListsWith(workId: $w) }", json!({ "w": w[1] }))
            .await,
    );
    assert_eq!(d["mySharedLists"], json!([{ "id": l, "workCount": 2 }]));
    assert_eq!(d["myLists"], json!([]));
    assert_eq!(d["myListsWith"], json!([l]));

    // the rest is still for the owner
    assert_eq!(
        error_code(&publish(&app, &bruno, &l, true).await),
        "NOT_FOUND"
    );
    assert_eq!(error_code(&invite(&app, &bruno, &l).await), "NOT_FOUND");
    for q in [
        "mutation($id: ID!) { deleteList(id: $id) }",
        "mutation($id: ID!) { cancelListInvite(id: $id) }",
        "mutation($id: ID!) { setListComments(id: $id, enabled: false) { id } }",
        "mutation($id: ID!) { saveList(id: $id, title: \"Meu\") { id } }",
    ] {
        let r = app.as_user(&bruno, q, json!({ "id": l })).await;
        assert_eq!(error_code(&r), "NOT_FOUND", "{q}");
    }

    // who sees a public list doesn't learn who helps
    data(publish(&app, &alice, &l, true).await);
    assert!(see(&app, Some(&carla), &l).await["members"].is_null());
    assert!(see(&app, None, &l).await["members"].is_null());
    data(publish(&app, &alice, &l, false).await);

    // expired, then cancelled
    sqlx::query("UPDATE list_invites SET expires_at = now() - interval '1 second'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(error_code(&join(&app, &carla, &t).await), "NOT_FOUND");
    assert!(see(&app, Some(&alice), &l).await["inviteExpiresAt"].is_null());
    let t = token(&app, &alice, &l).await;
    let q = "mutation($id: ID!) { cancelListInvite(id: $id) }";
    data(app.as_user(&alice, q, json!({ "id": l })).await);
    assert_eq!(error_code(&join(&app, &carla, &t).await), "NOT_FOUND");

    // taken out by the owner, never by the others; or leaving
    let t = token(&app, &alice, &l).await;
    data(join(&app, &carla, &t).await);
    let m = see(&app, Some(&alice), &l).await["members"].clone();
    assert_eq!(
        error_code(&remove(&app, &bruno, &m[1]["id"]).await),
        "NOT_FOUND"
    );
    data(remove(&app, &alice, &m[0]["id"]).await);
    data(remove(&app, &carla, &m[1]["id"]).await);
    assert!(see(&app, Some(&bruno), &l).await.is_null());
    assert_eq!(
        error_code(&set(&app, &bruno, &l, &w[1], false).await),
        "NOT_FOUND"
    );
    assert_eq!(see(&app, Some(&alice), &l).await["workCount"], 2);

    // blocking someone takes them out and the link stops working for them
    data(join(&app, &carla, &t).await);
    data(publish(&app, &alice, &l, true).await);
    block(&app, &carla, json!({ "listId": l })).await;
    assert_eq!(see(&app, Some(&alice), &l).await["members"], json!([]));
    assert_eq!(error_code(&join(&app, &carla, &t).await), "NOT_FOUND");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn editing_at_the_same_time(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let carla = app.register("carla").await;
    let l = create(&app, &alice, "Clube").await;
    let t = token(&app, &alice, &l).await;
    data(join(&app, &bruno, &t).await);
    let w = works(&app, 4).await;
    assert_eq!(w.len(), 4);

    // nobody's work is lost
    let (a, b, c, d) = tokio::join!(
        set(&app, &alice, &l, &w[0], true),
        set(&app, &bruno, &l, &w[1], true),
        set(&app, &alice, &l, &w[2], true),
        set(&app, &bruno, &l, &w[3], true),
    );
    for r in [a, b, c, d] {
        data(r);
    }
    let positions: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT position) FROM reading_list_works WHERE list_id = $1::uuid",
    )
    .bind(&l)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(positions, 4);
    assert_eq!(see(&app, Some(&alice), &l).await["workCount"], 4);

    // the last place is for one of the two
    sqlx::query(
        "WITH n AS (INSERT INTO users (id, email, username, display_name, password_hash) \
           SELECT gen_random_uuid(), 'm' || i || '@example.com', 'membro' || i, 'Membro', 'x' FROM generate_series(1, 18) i RETURNING id) \
         INSERT INTO list_members (list_id, user_id) SELECT $1::uuid, id FROM n",
    )
    .bind(&l)
    .execute(&app.pool)
    .await
    .unwrap();
    let dora = app.register("dora").await;
    let (a, b) = tokio::join!(join(&app, &carla, &t), join(&app, &dora, &t));
    let failed: Vec<_> = [a, b]
        .into_iter()
        .filter(|r| !r["errors"].is_null())
        .collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(error_code(&failed[0]), "CONFLICT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn talking_about_a_list(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let carla = app.register("carla").await;
    let moderator = app.user_with_role("moderadora", "moderator").await;
    let w = works(&app, 1).await;
    let l = create(&app, &alice, "Terror curto").await;
    data(set(&app, &alice, &l, &w[0], true).await);

    // private: nobody talks, and for the others it doesn't exist
    assert_eq!(
        error_code(&say(&app, &alice, &l, None, "Oi").await),
        "CONFLICT"
    );
    assert_eq!(
        error_code(&say(&app, &bruno, &l, None, "Oi").await),
        "NOT_FOUND"
    );
    data(publish(&app, &alice, &l, true).await);
    let first = data(say(&app, &bruno, &l, None, "Boa lista").await)["addComment"]["id"].clone();
    data(say(&app, &alice, &l, Some(&first), "Obrigada").await);
    let d = data(talk(&app, None, &l).await);
    assert_eq!(d["commentSpace"], json!({ "enabled": true, "count": 2 }));
    assert_eq!(d["comments"]["nodes"].as_array().unwrap().len(), 1);

    // either a chapter or a list
    let q = "query($l: ID) { commentSpace(listId: $l, chapterId: $l) { count } }";
    assert_eq!(
        error_code(&app.gql(q, json!({ "l": l })).await),
        "BAD_USER_INPUT"
    );
    assert_eq!(
        error_code(&app.gql(q, json!({ "l": null })).await),
        "BAD_USER_INPUT"
    );

    // the answer rings, and leads to the list
    let q = "{ unreadNotificationCount myNotifications { nodes { kind list { id } commentId } } }";
    let d = data(app.as_user(&bruno, q, json!({})).await);
    assert_eq!(d["unreadNotificationCount"], 1);
    let n = &d["myNotifications"]["nodes"][0];
    assert_eq!(n["kind"], "COMMENT_REPLY");
    assert_eq!(n["list"]["id"], json!(l));

    // reported: the moderator sees where it is
    let q = "mutation($id: ID!) { reportComment(id: $id, reason: SPAM) }";
    data(app.as_user(&carla, q, json!({ "id": first })).await);
    let queue = "{ pendingCommentCount commentQueue(status: PENDING) { totalCount nodes { id version chapterId workId listId listTitle } } }";
    let d = data(app.as_user(&moderator, queue, json!({})).await);
    assert_eq!(d["pendingCommentCount"], 1);
    let c = d["commentQueue"]["nodes"][0].clone();
    assert_eq!(c["listTitle"], "Terror curto");
    assert_eq!(c["listId"], json!(l));
    assert!(c["chapterId"].is_null() && c["workId"].is_null());

    // private again: it waits with the list
    data(publish(&app, &alice, &l, false).await);
    let d = data(app.as_user(&moderator, queue, json!({})).await);
    assert_eq!(d["pendingCommentCount"], 0);
    assert_eq!(d["commentQueue"]["totalCount"], 0);
    assert_eq!(error_code(&talk(&app, Some(&bruno), &l).await), "NOT_FOUND");
    let bell = "{ unreadNotificationCount myNotifications { nodes { kind } } }";
    let d = data(app.as_user(&bruno, bell, json!({})).await);
    assert_eq!(d["unreadNotificationCount"], 0);
    assert_eq!(d["myNotifications"]["nodes"], json!([]));
    data(publish(&app, &alice, &l, true).await);
    let q = "mutation($id: ID!, $v: Int!) { moderateComment(id: $id, version: $v, action: HIDE) }";
    data(
        app.as_user(&moderator, q, json!({ "id": c["id"], "v": c["version"] }))
            .await,
    );

    // the owner turns them off, and back on with everything there
    let q = "mutation($id: ID!, $e: Boolean!) { setListComments(id: $id, enabled: $e) { commentsEnabled } }";
    data(app.as_user(&alice, q, json!({ "id": l, "e": false })).await);
    let d = data(talk(&app, Some(&bruno), &l).await);
    assert_eq!(d["commentSpace"], json!({ "enabled": false, "count": 0 }));
    assert_eq!(d["comments"]["nodes"], json!([]));
    assert_eq!(
        error_code(&say(&app, &bruno, &l, None, "Oi").await),
        "CONFLICT"
    );
    data(app.as_user(&alice, q, json!({ "id": l, "e": true })).await);

    // blocked by the owner: may read, can't write there
    let last = data(say(&app, &carla, &l, None, "Olá").await)["addComment"]["id"].clone();
    block(&app, &alice, json!({ "commentId": last })).await;
    data(talk(&app, Some(&carla), &l).await);
    assert_eq!(
        error_code(&say(&app, &carla, &l, None, "Oi").await),
        "FORBIDDEN"
    );
    data(
        app.as_user(
            &carla,
            "mutation($id: ID!) { deleteComment(id: $id) }",
            json!({ "id": last }),
        )
        .await,
    );
}
