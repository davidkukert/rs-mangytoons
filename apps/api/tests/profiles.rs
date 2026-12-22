//! Public pages of readers, following and blocking.

mod common;

use common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const PAGE: &str = "query($id: ID!) { profile(id: $id) { name bio since followerCount showsLists mine listed following blocked reported lists { totalCount nodes { title } } } }";

async fn save(app: &TestApp, s: &Session, input: Value) -> Value {
    let q = "mutation($i: SaveProfileInput!) { saveProfile(input: $i) { id state isPublic bio } }";
    let mut i = json!({ "isPublic": true, "bio": "", "showLists": true, "showSince": false });
    for (k, v) in input.as_object().unwrap() {
        i[k] = v.clone();
    }
    app.as_user(s, q, json!({ "i": i })).await
}

/// Opens the page of the user and returns its id.
async fn open(app: &TestApp, s: &Session) -> String {
    data(save(app, s, json!({})).await)["saveProfile"]["id"]
        .as_str()
        .unwrap()
        .into()
}

async fn page(app: &TestApp, s: Option<&Session>, id: &str) -> Value {
    let v = json!({ "id": id });
    let r = match s {
        Some(s) => app.as_user(s, PAGE, v).await,
        None => app.gql(PAGE, v).await,
    };
    data(r)["profile"].clone()
}

async fn follow(app: &TestApp, s: &Session, id: &str, on: bool) -> Value {
    let q = "mutation($p: ID!, $f: Boolean!) { setFollowing(profileId: $p, following: $f) { following followerCount } }";
    app.as_user(s, q, json!({ "p": id, "f": on })).await
}

async fn block(app: &TestApp, s: &Session, person: Value, on: bool) -> Value {
    let q = "mutation($p: PersonInput!, $b: Boolean!) { setBlocked(person: $p, blocked: $b) }";
    app.as_user(s, q, json!({ "p": person, "b": on })).await
}

async fn list(app: &TestApp, s: &Session, title: &str, with_work: bool) -> String {
    let q = "mutation($t: String!) { saveList(title: $t) { id } }";
    let id = data(app.as_user(s, q, json!({ "t": title })).await)["saveList"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    if with_work {
        fill(app, s, &id).await;
    }
    id
}

async fn fill(app: &TestApp, s: &Session, id: &str) {
    let w: String = sqlx::query_scalar("SELECT id::text FROM works WHERE publication_status = 'published' AND deleted_at IS NULL ORDER BY id LIMIT 1")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let q = "mutation($l: ID!, $w: ID!) { setWorkInList(listId: $l, workId: $w, present: true) { id } }";
    data(app.as_user(s, q, json!({ "l": id, "w": w })).await);
}

async fn publish(app: &TestApp, s: &Session, id: &str, on: bool) {
    let q = "mutation($id: ID!, $p: Boolean!) { setListPublic(id: $id, public: $p) { state } }";
    data(app.as_user(s, q, json!({ "id": id, "p": on })).await);
}

/// `(kind, list, actor)` of each notice; the unread count must agree.
async fn notices(app: &TestApp, s: &Session) -> Vec<Value> {
    let q = "{ unreadNotificationCount myNotifications { nodes { kind actor list { title ownerProfileId } } } }";
    let d = data(app.as_user(s, q, json!({})).await);
    let n = d["myNotifications"]["nodes"].as_array().unwrap().clone();
    assert_eq!(d["unreadNotificationCount"], n.len());
    n
}

async fn queue(app: &TestApp, s: &Session, status: &str) -> Vec<Value> {
    let q = "query($s: CommentQueueStatus!) { pendingProfileCount profileQueue(status: $s) { totalCount nodes { id version name bio words awaitsApproval hidden reports { reason count } author { username } } } }";
    let d = data(app.as_user(s, q, json!({ "s": status })).await);
    let nodes = d["profileQueue"]["nodes"].as_array().unwrap().clone();
    assert_eq!(d["profileQueue"]["totalCount"], nodes.len());
    nodes
}

async fn decide(app: &TestApp, s: &Session, id: &str, version: &Value, d: &str) -> Value {
    let q = "mutation($id: ID!, $v: Int!, $d: ListDecision!) { moderateProfile(id: $id, version: $v, decision: $d) }";
    app.as_user(s, q, json!({ "id": id, "v": version, "d": d }))
        .await
}

async fn rename(app: &TestApp, s: &Session, name: &str) {
    let q = "mutation($n: String) { updateProfile(input: { displayName: $n }) { displayName } }";
    data(app.as_user(s, q, json!({ "n": name })).await);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_page_shows_only_what_was_chosen(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;

    let mine = "{ myProfile { id state isPublic showLists showSince followerCount } }";
    assert_eq!(
        error_code(&app.gql(mine, json!({})).await),
        "UNAUTHENTICATED"
    );
    // off until each one turns it on
    let d = data(app.as_user(&alice, mine, json!({})).await);
    assert_eq!(
        d["myProfile"],
        json!({ "id": null, "state": "PRIVATE", "isPublic": false, "showLists": true, "showSince": false, "followerCount": 0 })
    );
    let l = list(&app, &alice, "Terror curto", true).await;
    publish(&app, &alice, &l, true).await;
    list(&app, &alice, "Segredo", true).await;
    let owner = "query($id: ID!) { readingList(id: $id) { ownerProfileId } }";
    let d = data(app.gql(owner, json!({ "id": l })).await);
    assert!(d["readingList"]["ownerProfileId"].is_null());

    let long = save(&app, &alice, json!({ "bio": "a".repeat(301) })).await;
    assert_eq!(error_code(&long), "BAD_USER_INPUT");
    let d = data(
        save(
            &app,
            &alice,
            json!({ "isPublic": false, "bio": "Leio terror" }),
        )
        .await,
    );
    let id = d["saveProfile"]["id"].as_str().unwrap().to_string();
    assert!(page(&app, None, &id).await.is_null());
    assert!(page(&app, Some(&bruno), &id).await.is_null());
    assert_eq!(page(&app, Some(&alice), &id).await["listed"], false);

    data(save(&app, &alice, json!({ "bio": "Leio terror" })).await);
    let p = page(&app, None, &id).await;
    assert_eq!(
        (&p["bio"], &p["since"], &p["mine"]),
        (&json!("Leio terror"), &Value::Null, &json!(false))
    );
    assert_eq!(p["lists"]["nodes"], json!([{ "title": "Terror curto" }]));
    let d = data(app.gql(owner, json!({ "id": l })).await);
    assert_eq!(d["readingList"]["ownerProfileId"], id);

    data(
        save(
            &app,
            &alice,
            json!({ "showLists": false, "showSince": true }),
        )
        .await,
    );
    let p = page(&app, None, &id).await;
    assert_eq!(
        (&p["showsLists"], &p["lists"]["totalCount"]),
        (&json!(false), &json!(0))
    );
    assert!(p["since"].is_string());

    // the account behind it left: so does the page
    sqlx::query("UPDATE users SET status = 'suspended' WHERE id = (SELECT user_id FROM profiles WHERE id = $1::uuid)")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();
    assert!(page(&app, None, &id).await.is_null());
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn following_brings_new_lists_once(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let carla = app.register("carla").await;
    let old = list(&app, &alice, "Antiga", true).await;
    publish(&app, &alice, &old, true).await;
    let id = open(&app, &alice).await;

    assert_eq!(
        error_code(&follow(&app, &alice, &id, true).await),
        "BAD_USER_INPUT"
    );
    // repeated and at the same time: one follower
    let (a, b) = tokio::join!(
        follow(&app, &bruno, &id, true),
        follow(&app, &bruno, &id, true)
    );
    data(a);
    data(b);
    let d = data(follow(&app, &carla, &id, true).await);
    assert_eq!(
        d["setFollowing"],
        json!({ "following": true, "followerCount": 2 })
    );
    let off =
        "mutation { setNotificationPreference(topic: NEW_LIST, channel: BELL, enabled: false) }";
    data(app.as_user(&carla, off, json!({})).await);

    // an empty list is no news until it has something to read
    let l = list(&app, &alice, "Nova", false).await;
    publish(&app, &alice, &l, true).await;
    assert!(notices(&app, &bruno).await.is_empty());
    fill(&app, &alice, &l).await;
    let n = notices(&app, &bruno).await;
    assert_eq!(n.len(), 1);
    assert_eq!(
        (&n[0]["kind"], &n[0]["list"]["title"]),
        (&json!("NEW_LIST"), &json!("Nova"))
    );
    assert!(n[0]["actor"].is_string());
    assert!(notices(&app, &carla).await.is_empty());
    // out and in again: nothing new; and the notice hides with the list
    publish(&app, &alice, &l, false).await;
    assert!(notices(&app, &bruno).await.is_empty());
    publish(&app, &alice, &l, true).await;
    assert_eq!(notices(&app, &bruno).await.len(), 1);

    let q = "{ myFollowing { totalCount nodes { id following } } }";
    let d = data(app.as_user(&bruno, q, json!({})).await);
    assert_eq!(
        d["myFollowing"],
        json!({ "totalCount": 1, "nodes": [{ "id": id, "following": true }] })
    );
    // a closed page tells nobody
    data(save(&app, &alice, json!({ "isPublic": false })).await);
    let d = data(app.as_user(&bruno, q, json!({})).await);
    assert_eq!(d["myFollowing"]["totalCount"], 0);
    let l = list(&app, &alice, "Discreta", true).await;
    publish(&app, &alice, &l, true).await;
    assert_eq!(notices(&app, &bruno).await.len(), 1);
    assert_eq!(
        error_code(&follow(&app, &carla, &id, true).await),
        "NOT_FOUND"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn blocking(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let chapter: String = sqlx::query_scalar("SELECT id::text FROM chapters WHERE work_id = '0193f000-0000-7000-8000-000000000501' ORDER BY number LIMIT 1")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let write = async |s: &Session, parent: Option<&str>| {
        let q = "mutation($i: CommentInput!) { addComment(input: $i) { id } }";
        let i = json!({ "chapterId": chapter, "parentId": parent, "body": "Olá" });
        app.as_user(s, q, json!({ "i": i })).await
    };
    let id = open(&app, &alice).await;
    let theirs = open(&app, &bruno).await;
    data(follow(&app, &bruno, &id, true).await);
    data(follow(&app, &alice, &theirs, true).await);
    let first = data(write(&alice, None).await)["addComment"]["id"].clone();
    let first = first.as_str().unwrap();
    let answer = data(write(&bruno, Some(first)).await)["addComment"]["id"].clone();
    assert_eq!(notices(&app, &alice).await.len(), 1);

    // by a comment: the account is never shown
    let who = json!({ "commentId": answer });
    assert_eq!(
        error_code(&block(&app, &bruno, who.clone(), true).await),
        "BAD_USER_INPUT"
    );
    let both = json!({ "commentId": answer, "profileId": theirs });
    assert!(block(&app, &alice, both, true).await["errors"].is_array());
    data(block(&app, &alice, who.clone(), true).await);
    data(block(&app, &alice, who.clone(), true).await);
    assert!(notices(&app, &alice).await.is_empty());
    assert!(page(&app, Some(&bruno), &id).await.is_null());
    let p = page(&app, Some(&alice), &theirs).await;
    assert_eq!(
        (&p["blocked"], &p["following"], &p["followerCount"]),
        (&json!(true), &json!(false), &json!(0))
    );
    assert_eq!(page(&app, None, &id).await["followerCount"], 0);
    assert_eq!(
        error_code(&follow(&app, &bruno, &id, true).await),
        "NOT_FOUND"
    );
    assert_eq!(
        error_code(&follow(&app, &alice, &theirs, true).await),
        "CONFLICT"
    );
    assert_eq!(error_code(&write(&bruno, Some(first)).await), "FORBIDDEN");
    let q =
        "query($id: ID!) { commentReplies(commentId: $id) { nodes { blocked authorProfileId } } }";
    let d = data(app.as_user(&alice, q, json!({ "id": first })).await);
    assert_eq!(
        d["commentReplies"]["nodes"],
        json!([{ "blocked": true, "authorProfileId": theirs }])
    );
    let d = data(app.as_user(&bruno, q, json!({ "id": first })).await);
    assert_eq!(d["commentReplies"]["nodes"][0]["blocked"], false);

    // only whoever blocked takes it back
    let mine = "{ myBlocks { id name } }";
    let d = data(app.as_user(&alice, mine, json!({})).await);
    let b = d["myBlocks"][0]["id"].clone();
    assert_eq!(d["myBlocks"].as_array().unwrap().len(), 1);
    let undo = "mutation($id: ID!) { unblock(id: $id) }";
    data(app.as_user(&bruno, undo, json!({ "id": b })).await);
    assert!(page(&app, Some(&bruno), &id).await.is_null());
    data(app.as_user(&alice, undo, json!({ "id": b })).await);
    assert_eq!(page(&app, Some(&bruno), &id).await["following"], false);

    // following and blocking at once: whoever is blocked never stays
    for _ in 0..5 {
        let person = json!({ "profileId": theirs });
        let (_, b) = tokio::join!(
            follow(&app, &bruno, &id, true),
            block(&app, &alice, person.clone(), true)
        );
        data(b);
        assert_eq!(page(&app, None, &id).await["followerCount"], 0);
        data(block(&app, &alice, person, false).await);
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn moderating_pages(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let ban = "mutation { addBannedWord(word: \"praga\") { enabled } }";
    data(app.as_user(&moderator, ban, json!({})).await);

    // a banned word waits for approval
    let d = data(save(&app, &alice, json!({ "bio": "Que PRAGA" })).await);
    assert_eq!(d["saveProfile"]["state"], "IN_REVIEW");
    let id = d["saveProfile"]["id"].as_str().unwrap().to_string();
    assert!(page(&app, None, &id).await.is_null());
    assert_eq!(
        error_code(
            &app.as_user(&bruno, "{ profileQueue { totalCount } }", json!({}))
                .await
        ),
        "FORBIDDEN"
    );
    assert_eq!(
        error_code(&decide(&app, &bruno, &id, &json!(1), "APPROVE").await),
        "FORBIDDEN"
    );
    let q = queue(&app, &moderator, "PENDING").await;
    assert_eq!(
        (&q[0]["words"], &q[0]["awaitsApproval"]),
        (&json!(["praga"]), &json!(true))
    );
    data(decide(&app, &moderator, &id, &q[0]["version"], "APPROVE").await);
    assert_eq!(page(&app, None, &id).await["bio"], "Que PRAGA");
    assert_eq!(notices(&app, &alice).await[0]["kind"], "PROFILE_APPROVED");

    // the name is on the page too, and the old decision is not for it
    rename(&app, &alice, "Praga da Ana").await;
    assert!(page(&app, None, &id).await.is_null());
    let r = decide(&app, &moderator, &id, &q[0]["version"], "APPROVE").await;
    assert_eq!(error_code(&r), "CONFLICT");
    let q = queue(&app, &moderator, "PENDING").await;
    assert_eq!(q[0]["name"], "Praga da Ana");
    data(decide(&app, &moderator, &id, &q[0]["version"], "REFUSE").await);
    let state = "{ myProfile { state isPublic } }";
    let d = data(app.as_user(&alice, state, json!({})).await);
    assert_eq!(
        d["myProfile"],
        json!({ "state": "REFUSED", "isPublic": false })
    );
    rename(&app, &alice, "Ana").await;
    data(save(&app, &alice, json!({ "bio": "Leio terror" })).await);
    assert_eq!(page(&app, None, &id).await["name"], "Ana");

    // reported: stays up until someone decides
    let flag = "mutation($id: ID!) { reportProfile(id: $id, reason: OFFENSIVE) }";
    let v = json!({ "id": id });
    assert_eq!(
        error_code(&app.as_user(&alice, flag, v.clone()).await),
        "BAD_USER_INPUT"
    );
    data(app.as_user(&bruno, flag, v.clone()).await);
    data(app.as_user(&bruno, flag, v).await);
    assert_eq!(page(&app, Some(&bruno), &id).await["reported"], true);
    let q = queue(&app, &moderator, "PENDING").await;
    assert_eq!(
        q[0]["reports"],
        json!([{ "reason": "OFFENSIVE", "count": 1 }])
    );
    data(decide(&app, &moderator, &id, &q[0]["version"], "HIDE").await);
    assert!(page(&app, None, &id).await.is_null());
    assert!(queue(&app, &moderator, "PENDING").await.is_empty());
    let q = queue(&app, &moderator, "HIDDEN").await;
    data(decide(&app, &moderator, &id, &q[0]["version"], "RESTORE").await);
    assert_eq!(page(&app, None, &id).await["bio"], "Leio terror");
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE action LIKE 'profile.%' ORDER BY created_at",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        actions,
        [
            "profile.approved",
            "profile.refused",
            "profile.hidden",
            "profile.restored"
        ]
    );

    // who is suspended publishes nothing new, but can close the page
    let suspend = "mutation($u: ID!) { suspendCommenter(userId: $u, days: 1, reason: \"\") }";
    let user: String = sqlx::query_scalar("SELECT user_id::text FROM profiles WHERE id = $1::uuid")
        .bind(&id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    data(app.as_user(&moderator, suspend, json!({ "u": user })).await);
    let r = save(&app, &alice, json!({ "bio": "Outra coisa" })).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    let shut = json!({ "isPublic": false, "bio": "Leio terror" });
    data(save(&app, &alice, shut).await);
    let r = save(&app, &alice, json!({ "bio": "Leio terror" })).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
}
