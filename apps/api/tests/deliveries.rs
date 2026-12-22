//! Notices by push and in the daily e-mail.

mod common;

use chrono::{Duration, Utc};
use common::{data, error_code, session_from, Session, TestApp, PASSWORD};
use infrastructure::push::PushError;
use serde_json::{json, Value};
use sqlx::PgPool;

/// Seeded published work.
const WORK: &str = "0193f000-0000-7000-8000-000000000501";
/// The browser of RFC 8291.
const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

async fn call(app: &TestApp, s: &Session, query: &str, variables: Value) -> Value {
    data(app.as_user(s, query, variables).await)
}

async fn want(app: &TestApp, s: &Session, topic: &str, channel: &str, on: bool) {
    let q = "mutation($t: NotificationTopic!, $c: NotificationChannel!, $e: Boolean!) { setNotificationPreference(topic: $t, channel: $c, enabled: $e) }";
    call(app, s, q, json!({ "t": topic, "c": channel, "e": on })).await;
}

async fn browser(app: &TestApp, s: &Session, name: &str) -> Value {
    let q = "mutation($i: PushBrowserInput!) { savePushBrowser(input: $i) }";
    let endpoint = if name.contains(':') {
        name.to_string()
    } else {
        format!("https://fcm.googleapis.com/fcm/send/{name}")
    };
    let i = json!({ "endpoint": endpoint, "p256dh": P256DH, "auth": AUTH });
    app.as_user(s, q, json!({ "i": i })).await
}

async fn read_along(app: &TestApp, s: &Session) {
    let q = "mutation($w: ID!) { setLibraryStatus(workId: $w, status: READING) { status } }";
    call(app, s, q, json!({ "w": WORK })).await;
}

async fn new_chapter(app: &TestApp, editor: &Session, number: f64) -> String {
    let q =
        "mutation($w: ID!, $i: ChapterInputGql!) { createChapter(workId: $w, input: $i) { id } }";
    let i = json!({ "number": number, "title": "Novo" });
    let d = call(app, editor, q, json!({ "w": WORK, "i": i })).await;
    let id = d["createChapter"]["id"].as_str().unwrap().to_string();
    sqlx::query("UPDATE chapters SET page_count = 5 WHERE id = $1::uuid")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();
    let q = "mutation($id: ID!) { publishChapter(id: $id) { id } }";
    call(app, editor, q, json!({ "id": id })).await;
    id
}

async fn bell(app: &TestApp, s: &Session) -> i64 {
    let d = call(
        app,
        s,
        "{ unreadNotificationCount myNotifications { totalCount } }",
        json!({}),
    )
    .await;
    assert_eq!(
        d["unreadNotificationCount"],
        d["myNotifications"]["totalCount"]
    );
    d["unreadNotificationCount"].as_i64().unwrap()
}

async fn due_now(app: &TestApp) {
    sqlx::query("UPDATE deliveries SET next_at = now()")
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn queued(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM deliveries WHERE status = 'pending'")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

/// The code after `#<name>=` in the last e-mail.
fn link(app: &TestApp, name: &str) -> String {
    let body = app.mailer.sent().pop().unwrap().body;
    let from = body.find(&format!("/emails#{name}=")).unwrap();
    let rest = &body[from..];
    rest[rest.find('=').unwrap() + 1..]
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

async fn confirm(app: &TestApp, s: &Session) {
    call(app, s, "mutation { sendEmailConfirmation }", json!({})).await;
    let q = "mutation($t: String!) { confirmEmail(token: $t) }";
    let d = data(app.gql(q, json!({ "t": link(app, "confirmar") })).await);
    assert_eq!(d["confirmEmail"], true);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn push_messages(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    read_along(&app, &alice).await;
    read_along(&app, &bruno).await;

    // nothing without asking, even with the browser ready
    data(browser(&app, &alice, "a1").await);
    data(browser(&app, &bruno, "b1").await);
    new_chapter(&app, &editor, 10.0).await;
    assert_eq!(queued(&app).await, 0);

    // only push, not the bell
    want(&app, &alice, "NEW_CHAPTER", "PUSH", true).await;
    want(&app, &alice, "NEW_CHAPTER", "BELL", false).await;
    let id = new_chapter(&app, &editor, 11.0).await;
    assert_eq!(bell(&app, &alice).await, 1);
    assert_eq!(bell(&app, &bruno).await, 2);

    // two instances, one message
    let (a, b) = tokio::join!(app.app.deliver_pending(), app.app.deliver_pending());
    assert_eq!(a.unwrap() + b.unwrap(), 1);
    let sent = app.push.sent();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].0.ends_with("/a1"));
    assert_eq!(sent[0].1["body"], "Capítulo 11 disponível");
    assert_eq!(sent[0].1["url"], format!("/ler/{id}"));

    // every device where the person is; the one that left gets nothing
    let phone = session_from(&data(app.login("alice", PASSWORD).await)["login"]);
    data(browser(&app, &phone, "a2").await);
    new_chapter(&app, &editor, 12.0).await;
    app.app.deliver_pending().await.unwrap();
    assert_eq!(app.push.sent().len(), 3);
    call(&app, &phone, "mutation { logout }", json!({})).await;
    new_chapter(&app, &editor, 13.0).await;
    app.app.deliver_pending().await.unwrap();
    assert_eq!(app.push.sent().len(), 4);

    // turned off in the meantime
    new_chapter(&app, &editor, 14.0).await;
    want(&app, &alice, "NEW_CHAPTER", "PUSH", false).await;
    app.app.deliver_pending().await.unwrap();
    assert_eq!(app.push.sent().len(), 4);
    want(&app, &alice, "NEW_CHAPTER", "PUSH", true).await;

    // read before it left
    let id = new_chapter(&app, &editor, 15.0).await;
    sqlx::query("UPDATE notifications SET read_at = now() WHERE chapter_id = $1::uuid")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();
    app.app.deliver_pending().await.unwrap();
    assert_eq!(app.push.sent().len(), 4);
    assert_eq!(queued(&app).await, 0);

    // the browser unsubscribed: forgotten
    app.push.fail_with(Some(PushError::Gone));
    new_chapter(&app, &editor, 16.0).await;
    app.app.deliver_pending().await.unwrap();
    assert_eq!(queued(&app).await, 0);
    let here = "{ deliveryOptions { pushPublicKey pushHere emailAvailable emailConfirmed } }";
    let d = call(&app, &alice, here, json!({})).await;
    assert_eq!(
        d["deliveryOptions"],
        json!({ "pushPublicKey": "test-key", "pushHere": false, "emailAvailable": true, "emailConfirmed": false })
    );
    new_chapter(&app, &editor, 17.0).await;
    assert_eq!(queued(&app).await, 0);

    // only the services of the browsers
    for bad in [
        "https://127.0.0.1/x",
        "https://example.com/x",
        "http://fcm.googleapis.com/x",
    ] {
        let r = browser(&app, &alice, bad).await;
        assert_eq!(error_code(&r), "BAD_USER_INPUT", "{bad}");
    }
    let q = "mutation($i: PushBrowserInput!) { savePushBrowser(input: $i) }";
    let i = json!({ "endpoint": "https://web.push.apple.com/x", "p256dh": AUTH, "auth": AUTH });
    let r = app.as_user(&alice, q, json!({ "i": i })).await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    let r = app.gql(q, json!({ "i": i })).await;
    assert_eq!(error_code(&r), "UNAUTHENTICATED");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_daily_email(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    read_along(&app, &alice).await;
    read_along(&app, &bruno).await;
    let day = |n: i64| Utc::now() + Duration::days(n);

    // wanted, but the address is not confirmed: nothing
    want(&app, &alice, "NEW_CHAPTER", "EMAIL", true).await;
    new_chapter(&app, &editor, 10.0).await;
    assert_eq!(app.app.enqueue_digests(day(1)).await.unwrap(), 0);
    assert!(app.mailer.sent().is_empty());

    // an old link stops working when there is a new one
    call(
        &app,
        &alice,
        "mutation { sendEmailConfirmation }",
        json!({}),
    )
    .await;
    let old = link(&app, "confirmar");
    confirm(&app, &alice).await;
    let q = "mutation($t: String!) { confirmEmail(token: $t) }";
    let d = data(app.gql(q, json!({ "t": old })).await);
    assert_eq!(d["confirmEmail"], false);
    // confirmed already: no more messages
    let n = app.mailer.sent().len();
    call(
        &app,
        &alice,
        "mutation { sendEmailConfirmation }",
        json!({}),
    )
    .await;
    assert_eq!(app.mailer.sent().len(), n);
    // confirmed, but wanting nothing
    confirm(&app, &bruno).await;

    // from the confirmation on, once a day, for whoever asked
    let a = new_chapter(&app, &editor, 11.0).await;
    let b = new_chapter(&app, &editor, 12.0).await;
    let n = app.mailer.sent().len();
    let (x, y) = tokio::join!(
        app.app.enqueue_digests(day(1)),
        app.app.enqueue_digests(day(1))
    );
    assert_eq!(x.unwrap() + y.unwrap(), 1);
    app.app.deliver_pending().await.unwrap();
    assert_eq!(app.app.enqueue_digests(day(1)).await.unwrap(), 0);
    let sent = app.mailer.sent();
    assert_eq!(sent.len(), n + 1);
    let mail = sent.last().unwrap();
    assert_eq!(mail.to, "alice@example.com");
    assert!(mail.body.contains("Capítulo 11 disponível"));
    assert!(mail.body.contains(&format!("/ler/{a}")) && mail.body.contains(&format!("/ler/{b}")));
    assert!(!mail.body.contains("Capítulo 10 "));
    assert!(mail.unsubscribe.is_some());

    // nothing new, nothing sent
    assert_eq!(app.app.enqueue_digests(day(2)).await.unwrap(), 1);
    app.app.deliver_pending().await.unwrap();
    assert_eq!(app.mailer.sent().len(), n + 1);

    // another address has to be confirmed again
    sqlx::query("UPDATE users SET email = 'nova@example.com' WHERE id = $1::uuid")
        .bind(&alice.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(app.app.enqueue_digests(day(3)).await.unwrap(), 0);
    sqlx::query("UPDATE users SET email = 'alice@example.com' WHERE id = $1::uuid")
        .bind(&alice.user_id)
        .execute(&app.pool)
        .await
        .unwrap();

    // the link of the e-mail stops them, without signing in
    let t = link(&app, "sair");
    let q = "mutation($t: String!) { unsubscribeEmails(token: $t) }";
    let d = data(app.gql(q, json!({ "t": "outro" })).await);
    assert_eq!(d["unsubscribeEmails"], false);
    assert_eq!(app.app.enqueue_digests(day(4)).await.unwrap(), 1);
    for _ in 0..2 {
        let d = data(app.gql(q, json!({ "t": t })).await);
        assert_eq!(d["unsubscribeEmails"], true);
    }
    assert_eq!(queued(&app).await, 0);
    assert_eq!(app.app.enqueue_digests(day(5)).await.unwrap(), 0);
    let prefs = "{ notificationPreferences { channel enabled } }";
    let d = call(&app, &alice, prefs, json!({})).await;
    let on = d["notificationPreferences"].as_array().unwrap().iter();
    assert_eq!(on.filter(|p| p["enabled"] == true).count(), 4);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn following_what_was_sent(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let moderator = app.user_with_role("modera", "moderator").await;
    let alice = app.register("alice").await;
    read_along(&app, &alice).await;
    want(&app, &alice, "NEW_CHAPTER", "EMAIL", true).await;
    want(&app, &alice, "NEW_CHAPTER", "PUSH", true).await;
    confirm(&app, &alice).await;
    data(browser(&app, &alice, "a1").await);
    new_chapter(&app, &admin, 10.0).await;
    let tomorrow = Utc::now() + Duration::days(1);
    assert_eq!(app.app.enqueue_digests(tomorrow).await.unwrap(), 1);

    let problems = "{ deliveryProblems { totalCount nodes { id username channel status attempts error nextAttemptAt } } }";
    let overview = "{ deliveryOverview { pushAvailable emailAvailable browsers readers totals { channel status count } } }";
    for q in [problems, overview, "mutation { sendTestEmail }"] {
        for s in [&moderator, &alice] {
            assert_eq!(error_code(&app.as_user(s, q, json!({})).await), "FORBIDDEN");
        }
    }

    // tried five times, further and further apart
    app.mailer
        .fail_with(Some("550 <alice@example.com> mailbox full"));
    app.push
        .fail_with(Some(PushError::Permanent("push service: 403".into())));
    for attempt in 1..=5 {
        assert!(app.app.deliver_pending().await.unwrap() > 0);
        assert_eq!(app.app.deliver_pending().await.unwrap(), 0);
        let d = call(&app, &admin, problems, json!({})).await;
        assert_eq!(d["deliveryProblems"]["totalCount"], 2);
        let nodes = d["deliveryProblems"]["nodes"].as_array().unwrap();
        let of = |c: &str| nodes.iter().find(|n| n["channel"] == c).unwrap();
        // the push service refused: no point in insisting
        assert_eq!(of("PUSH")["status"], "FAILED");
        assert_eq!(of("PUSH")["attempts"], 1);
        let mail = of("EMAIL");
        assert_eq!(mail["attempts"], attempt);
        assert_eq!(mail["error"], "550 <<endereço>> mailbox full");
        let waiting = attempt < 5;
        assert_eq!(mail["status"], if waiting { "PENDING" } else { "FAILED" });
        assert_eq!(!mail["nextAttemptAt"].is_null(), waiting);
        due_now(&app).await;
    }
    assert_eq!(app.app.deliver_pending().await.unwrap(), 0);

    // fixed and sent again
    app.mailer.fail_with(None);
    app.push.fail_with(None);
    let d = call(&app, &admin, problems, json!({})).await;
    let retry = "mutation($id: ID!) { retryDelivery(id: $id) }";
    for n in d["deliveryProblems"]["nodes"].as_array().unwrap() {
        let v = json!({ "id": n["id"] });
        assert_eq!(
            error_code(&app.as_user(&alice, retry, v.clone()).await),
            "FORBIDDEN"
        );
        call(&app, &admin, retry, v.clone()).await;
        assert_eq!(
            error_code(&app.as_user(&admin, retry, v).await),
            "NOT_FOUND"
        );
    }
    assert_eq!(app.app.deliver_pending().await.unwrap(), 2);
    let d = call(&app, &admin, problems, json!({})).await;
    assert_eq!(d["deliveryProblems"]["totalCount"], 0);
    let d = call(&app, &admin, overview, json!({})).await;
    let o = &d["deliveryOverview"];
    assert_eq!((&o["browsers"], &o["readers"]), (&json!(1), &json!(1)));
    let sent: Vec<_> = o["totals"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["count"] != 0)
        .collect();
    assert_eq!(
        json!(sent),
        json!([
            { "channel": "PUSH", "status": "SENT", "count": 1 },
            { "channel": "EMAIL", "status": "SENT", "count": 1 }
        ])
    );

    // a message to check the server
    let d = call(&app, &admin, "mutation { sendTestEmail }", json!({})).await;
    assert!(d["sendTestEmail"].is_null());
    assert_eq!(app.mailer.sent().pop().unwrap().to, "chefe@example.com");
}
