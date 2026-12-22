//! Notifications about new chapters.

mod common;

use common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

/// Seeded published work.
const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const DRAFT_WORK: &str = "0193f000-0000-7000-8000-000000000505";
const LIST: &str = "query($first: Int, $after: String) { unreadNotificationCount myNotifications(first: $first, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { id readAt chapter { id } work { id } } } }";

async fn call(app: &TestApp, s: &Session, query: &str, variables: Value) -> Value {
    data(app.as_user(s, query, variables).await)
}

/// A draft chapter that can be published (page files do not matter here).
async fn draft(app: &TestApp, editor: &Session, work: &str, number: f64) -> String {
    let d = call(
        app,
        editor,
        "mutation($w: ID!, $i: ChapterInputGql!) { createChapter(workId: $w, input: $i) { id } }",
        json!({ "w": work, "i": { "number": number, "title": "Novo" } }),
    )
    .await;
    let id = d["createChapter"]["id"].as_str().unwrap().to_string();
    sqlx::query("UPDATE chapters SET page_count = 5 WHERE id = $1::uuid")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();
    id
}

async fn on_chapter(app: &TestApp, editor: &Session, mutation: &str, id: &str) {
    call(
        app,
        editor,
        &format!("mutation($id: ID!) {{ r: {mutation}(id: $id) {{ id }} }}"),
        json!({ "id": id }),
    )
    .await;
}

async fn follow(app: &TestApp, s: &Session, status: &str) {
    call(
        app,
        s,
        "mutation($w: ID!, $s: LibraryStatus!) { setLibraryStatus(workId: $w, status: $s) { status } }",
        json!({ "w": WORK, "s": status }),
    )
    .await;
}

async fn favorite(app: &TestApp, s: &Session) {
    call(
        app,
        s,
        "mutation($w: ID!) { addFavorite(workId: $w) { createdAt } }",
        json!({ "w": WORK }),
    )
    .await;
}

async fn unread(app: &TestApp, s: &Session) -> i64 {
    call(app, s, "query { unreadNotificationCount }", json!({})).await["unreadNotificationCount"]
        .as_i64()
        .unwrap()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn only_followers_are_notified_once(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let reading = app.register("reading").await;
    let both = app.register("both").await;
    let paused_favorite = app.register("pausedfav").await;
    let silenced = app.register("silenced").await;
    follow(&app, &reading, "READING").await;
    follow(&app, &both, "READING").await;
    favorite(&app, &both).await;
    follow(&app, &paused_favorite, "ON_HOLD").await;
    favorite(&app, &paused_favorite).await;
    follow(&app, &silenced, "READING").await;
    let mut others = vec![app.register("nobody").await];
    for (name, status) in [
        ("planning", "PLAN_TO_READ"),
        ("paused", "ON_HOLD"),
        ("finished", "COMPLETED"),
        ("dropped", "DROPPED"),
    ] {
        let s = app.register(name).await;
        follow(&app, &s, status).await;
        others.push(s);
    }
    let mute = "mutation($w: ID!, $m: Boolean!) { setWorkMuted(workId: $w, muted: $m) }";
    for _ in 0..2 {
        let d = call(&app, &silenced, mute, json!({ "w": WORK, "m": true })).await;
        assert_eq!(d["setWorkMuted"], true);
    }
    let muted = "query($w: ID!) { work(id: $w) { viewer { notificationsMuted } } }";
    let d = call(&app, &silenced, muted, json!({ "w": WORK })).await;
    assert_eq!(d["work"]["viewer"]["notificationsMuted"], true);
    let d = call(&app, &reading, muted, json!({ "w": WORK })).await;
    assert_eq!(d["work"]["viewer"]["notificationsMuted"], false);

    // publishing, unpublishing and publishing again is news only once
    let id = draft(&app, &editor, WORK, 10.0).await;
    for m in ["publishChapter", "unpublishChapter", "publishChapter"] {
        on_chapter(&app, &editor, m, &id).await;
    }
    for s in [&reading, &both, &paused_favorite] {
        let d = call(&app, s, LIST, json!({})).await;
        assert_eq!(d["unreadNotificationCount"], 1);
        assert_eq!(d["myNotifications"]["totalCount"], 1);
        let n = &d["myNotifications"]["nodes"][0];
        assert_eq!(n["chapter"]["id"], id);
        assert_eq!(n["work"]["id"], WORK);
        assert!(n["readAt"].is_null());
    }
    for s in others.iter().chain([&silenced]) {
        assert_eq!(unread(&app, s).await, 0);
    }

    // on schedule: the same rule
    let id = draft(&app, &editor, WORK, 11.0).await;
    sqlx::query(
        "UPDATE chapters SET scheduled_at = now() - interval '1 minute' WHERE id = $1::uuid",
    )
    .bind(&id)
    .execute(&app.pool)
    .await
    .unwrap();
    let (a, b) = tokio::join!(
        app.app.publish_due_chapters(),
        app.app.publish_due_chapters()
    );
    assert_eq!(a.unwrap().published + b.unwrap().published, 1);
    assert_eq!(unread(&app, &reading).await, 2);

    // not silenced any more: from now on
    call(&app, &silenced, mute, json!({ "w": WORK, "m": false })).await;
    assert_eq!(unread(&app, &silenced).await, 0);
    let id = draft(&app, &editor, WORK, 12.0).await;
    on_chapter(&app, &editor, "publishChapter", &id).await;
    assert_eq!(unread(&app, &silenced).await, 1);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn hidden_works_and_chapters_do_not_show(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let alice = app.register("alice").await;
    follow(&app, &alice, "READING").await;

    // the reader kept the work in the library from when it was public
    sqlx::query("INSERT INTO library_entries (user_id, work_id) SELECT user_id, $1::uuid FROM library_entries")
        .bind(DRAFT_WORK)
        .execute(&app.pool)
        .await
        .unwrap();
    let hidden = draft(&app, &editor, DRAFT_WORK, 1.0).await;
    on_chapter(&app, &editor, "publishChapter", &hidden).await;
    assert_eq!(unread(&app, &alice).await, 0);

    let a = draft(&app, &editor, WORK, 10.0).await;
    let b = draft(&app, &editor, WORK, 11.0).await;
    on_chapter(&app, &editor, "publishChapter", &a).await;
    on_chapter(&app, &editor, "publishChapter", &b).await;
    assert_eq!(unread(&app, &alice).await, 2);
    on_chapter(&app, &editor, "unpublishChapter", &a).await;
    on_chapter(&app, &editor, "deleteChapter", &b).await;
    let d = call(&app, &alice, LIST, json!({})).await;
    assert_eq!(d["unreadNotificationCount"], 0);
    assert_eq!(d["myNotifications"]["totalCount"], 0);
    assert_eq!(d["myNotifications"]["nodes"], json!([]));

    let res = app
        .as_user(
            &alice,
            "mutation($w: ID!) { setWorkMuted(workId: $w, muted: true) }",
            json!({ "w": DRAFT_WORK }),
        )
        .await;
    assert_eq!(error_code(&res), "NOT_FOUND");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn reading_and_marking_are_private(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let alice = app.register("alice").await;
    let bob = app.register("bob1").await;
    follow(&app, &alice, "READING").await;
    follow(&app, &bob, "READING").await;
    let mut chapters = Vec::new();
    for n in 0..5 {
        let id = draft(&app, &editor, WORK, 10.0 + f64::from(n)).await;
        on_chapter(&app, &editor, "publishChapter", &id).await;
        chapters.push(id);
    }

    // newest first, in pages
    let first = call(&app, &alice, LIST, json!({ "first": 3 })).await;
    let page = &first["myNotifications"];
    assert_eq!(page["pageInfo"]["hasNextPage"], true);
    let cursor = page["pageInfo"]["endCursor"].clone();
    let rest = call(&app, &alice, LIST, json!({ "first": 3, "after": cursor })).await;
    assert_eq!(rest["myNotifications"]["pageInfo"]["hasNextPage"], false);
    let ids = |d: &Value| -> Vec<String> {
        d["myNotifications"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["chapter"]["id"].as_str().unwrap().to_string())
            .collect()
    };
    let mut listed = [ids(&first), ids(&rest)].concat();
    listed.reverse();
    assert_eq!(listed, chapters);

    // another account cannot mark them
    let mark = "mutation($ids: [ID!]!) { markNotificationsRead(ids: $ids) }";
    let one = page["nodes"][0]["id"].clone();
    let d = call(&app, &bob, mark, json!({ "ids": [one] })).await;
    assert_eq!(d["markNotificationsRead"], 0);
    let d = call(&app, &alice, mark, json!({ "ids": [one, one] })).await;
    assert_eq!(d["markNotificationsRead"], 1);
    assert_eq!(unread(&app, &alice).await, 4);

    // reading a chapter marks its notification
    call(
        &app,
        &alice,
        "mutation($i: ReadingProgressInput!) { updateReadingProgress(input: $i) { applied } }",
        json!({ "i": { "chapterId": chapters[0], "pageNumber": 1, "clientUpdatedAt": chrono::Utc::now().to_rfc3339() } }),
    )
    .await;
    assert_eq!(unread(&app, &alice).await, 3);

    let all = "mutation { markAllNotificationsRead }";
    assert_eq!(
        call(&app, &alice, all, json!({})).await["markAllNotificationsRead"],
        3
    );
    assert_eq!(unread(&app, &alice).await, 0);
    assert_eq!(unread(&app, &bob).await, 5);

    // signed out, bad input
    for q in [
        "query { unreadNotificationCount }",
        "query { myNotifications { totalCount } }",
        all,
    ] {
        assert_eq!(error_code(&app.gql(q, json!({})).await), "UNAUTHENTICATED");
    }
    let many = vec![one; 101];
    let res = app.as_user(&alice, mark, json!({ "ids": many })).await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");

    // the periodic clean-up only drops what is older than 90 days
    sqlx::query(
        "UPDATE notifications SET created_at = now() - interval '91 days' WHERE chapter_id = $1::uuid",
    )
    .bind(&chapters[0])
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(app.app.delete_old_notifications().await.unwrap(), 2);
    assert_eq!(unread(&app, &bob).await, 4);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn ten_thousand_followers(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    sqlx::query(
        "INSERT INTO users (id, email, username, display_name, password_hash) \
         SELECT gen_random_uuid(), 'fan' || i || '@example.com', 'fan' || i, 'F', 'x' FROM generate_series(1, 10000) i",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO library_entries (user_id, work_id) SELECT id, $1::uuid FROM users WHERE username ~ '^fan[0-9]+$'",
    )
    .bind(WORK)
    .execute(&app.pool)
    .await
    .unwrap();
    let id = draft(&app, &editor, WORK, 10.0).await;
    let start = std::time::Instant::now();
    on_chapter(&app, &editor, "publishChapter", &id).await;
    println!("published to 10000 followers in {:?}", start.elapsed());
    let (rows, users): (i64, i64) =
        sqlx::query_as("SELECT count(*), count(DISTINCT user_id) FROM notifications")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!((rows, users), (10000, 10000));
}
