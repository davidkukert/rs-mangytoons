//! Comments: conversation, reports, banned words and moderation.

mod common;

use common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const FIELDS: &str = "id state body author spoiler editedAt replyCount mine reported";

async fn chapter(app: &TestApp) -> String {
    sqlx::query_scalar("SELECT id::text FROM chapters WHERE work_id = $1::uuid AND publication_status = 'published' ORDER BY position LIMIT 1")
        .bind(WORK)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn add(app: &TestApp, s: &Session, chapter: &str, parent: Option<&str>, body: &str) -> Value {
    let q = format!("mutation($i: CommentInput!) {{ addComment(input: $i) {{ {FIELDS} }} }}");
    app.as_user(
        s,
        &q,
        json!({ "i": { "chapterId": chapter, "parentId": parent, "body": body } }),
    )
    .await
}

async fn added(
    app: &TestApp,
    s: &Session,
    chapter: &str,
    parent: Option<&str>,
    body: &str,
) -> String {
    data(add(app, s, chapter, parent, body).await)["addComment"]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn edit(app: &TestApp, s: &Session, id: &str, body: &str) -> Value {
    let q = format!("mutation($id: ID!, $b: String!) {{ editComment(id: $id, body: $b, spoiler: true) {{ {FIELDS} }} }}");
    app.as_user(s, &q, json!({ "id": id, "b": body })).await
}

async fn list(app: &TestApp, s: Option<&Session>, chapter: &str) -> Value {
    let q = format!("query($c: ID!) {{ comments(chapterId: $c) {{ totalCount nodes {{ {FIELDS} }} }} commentSpace(chapterId: $c) {{ enabled count suspension {{ until }} }} }}");
    let v = json!({ "c": chapter });
    data(match s {
        Some(s) => app.as_user(s, &q, v).await,
        None => app.gql(&q, v).await,
    })
}

async fn replies(app: &TestApp, s: &Session, id: &str) -> Value {
    let q = format!(
        "query($c: ID!) {{ commentReplies(commentId: $c) {{ totalCount nodes {{ {FIELDS} }} }} }}"
    );
    data(app.as_user(s, &q, json!({ "c": id })).await)["commentReplies"].clone()
}

async fn flag(app: &TestApp, s: &Session, id: &str, reason: &str) -> Value {
    app.as_user(
        s,
        "mutation($id: ID!, $r: CommentReason!) { reportComment(id: $id, reason: $r) }",
        json!({ "id": id, "r": reason }),
    )
    .await
}

async fn queue(app: &TestApp, s: &Session, status: &str) -> Value {
    let q = "query($s: CommentQueueStatus!) { pendingCommentCount commentQueue(status: $s) { totalCount nodes { id version body hidden spoiler words reports { reason count } author { username suspended } workTitle chapterId } } }";
    data(app.as_user(s, q, json!({ "s": status })).await)
}

async fn decide(app: &TestApp, s: &Session, id: &str, version: i64, action: &str) -> Value {
    app.as_user(
        s,
        "mutation($id: ID!, $v: Int!, $a: ModerationAction!) { moderateComment(id: $id, version: $v, action: $a) }",
        json!({ "id": id, "v": version, "a": action }),
    )
    .await
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn conversation(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let ch = chapter(&app).await;

    let q = "mutation($i: CommentInput!) { addComment(input: $i) { id } }";
    let anon = app
        .gql(q, json!({ "i": { "chapterId": ch, "body": "oi" } }))
        .await;
    assert_eq!(error_code(&anon), "UNAUTHENTICATED");
    for body in [" \n ".to_string(), "\u{200B}".into(), "a".repeat(1001)] {
        assert_eq!(
            error_code(&add(&app, &alice, &ch, None, &body).await),
            "BAD_USER_INPUT"
        );
    }

    let first = added(&app, &alice, &ch, None, " Que <b>virada</b>! ").await;
    let reply = added(&app, &bruno, &ch, Some(&first), "Também achei").await;
    // one level only, and only in the same chapter
    assert_eq!(
        error_code(&add(&app, &alice, &ch, Some(&reply), "x").await),
        "BAD_USER_INPUT"
    );
    let other: String = sqlx::query_scalar("SELECT id::text FROM chapters WHERE id <> $1::uuid AND publication_status = 'published' LIMIT 1")
        .bind(&ch).fetch_one(&app.pool).await.unwrap();
    assert_eq!(
        error_code(&add(&app, &alice, &other, Some(&first), "x").await),
        "NOT_FOUND"
    );

    let l = list(&app, None, &ch).await;
    assert_eq!(l["commentSpace"]["count"], 2);
    let n = &l["comments"]["nodes"][0];
    assert_eq!(n["body"], "Que <b>virada</b>!");
    assert_eq!((&n["replyCount"], &n["mine"]), (&json!(1), &json!(false)));
    assert_eq!(
        replies(&app, &bruno, &first).await["nodes"][0]["mine"],
        true
    );

    // only the author edits and deletes
    assert_eq!(
        error_code(&edit(&app, &bruno, &first, "x").await),
        "NOT_FOUND"
    );
    let del = "mutation($id: ID!) { deleteComment(id: $id) }";
    let denied = app.as_user(&bruno, del, json!({ "id": first })).await;
    assert_eq!(error_code(&denied), "NOT_FOUND");
    let e = data(edit(&app, &alice, &first, "Que virada").await)["editComment"].clone();
    assert_eq!(
        (&e["body"], &e["spoiler"]),
        (&json!("Que virada"), &json!(true))
    );
    assert!(e["editedAt"].is_string());

    // deleted: the text is gone, the replies stay
    data(app.as_user(&alice, del, json!({ "id": first })).await);
    let l = list(&app, Some(&alice), &ch).await;
    let n = &l["comments"]["nodes"][0];
    assert_eq!(n["state"], "DELETED");
    assert!(n["body"].is_null() && n["author"].is_null());
    assert_eq!(l["commentSpace"]["count"], 1);
    assert_eq!(
        error_code(&add(&app, &bruno, &ch, Some(&first), "x").await),
        "NOT_FOUND"
    );
    data(app.as_user(&bruno, del, json!({ "id": reply })).await);
    let l = list(&app, Some(&alice), &ch).await;
    assert_eq!(l["comments"]["nodes"], json!([]));
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM comments WHERE body <> ''")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(kept, 0);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn reports_and_decisions(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let carla = app.register("carla").await;
    let moderator = app.user_with_role("moderadora", "moderator").await;
    let editor = app.user_with_role("editora", "editor").await;
    let ch = chapter(&app).await;
    let c = added(&app, &alice, &ch, None, "O vilão morre").await;

    assert_eq!(
        error_code(&flag(&app, &alice, &c, "SPAM").await),
        "BAD_USER_INPUT"
    );
    data(flag(&app, &bruno, &c, "SPOILER").await);
    data(flag(&app, &bruno, &c, "SPAM").await); // the first one counts
    data(flag(&app, &carla, &c, "SPOILER").await);
    assert_eq!(
        list(&app, Some(&bruno), &ch).await["comments"]["nodes"][0]["reported"],
        true
    );

    for s in [&alice, &editor] {
        let r = decide(&app, s, &c, 1, "HIDE").await;
        assert_eq!(error_code(&r), "FORBIDDEN");
        let r = app.as_user(s, "{ pendingCommentCount }", json!({})).await;
        assert_eq!(error_code(&r), "FORBIDDEN");
    }

    let q = queue(&app, &moderator, "PENDING").await;
    assert_eq!(q["pendingCommentCount"], 1);
    let n = &q["commentQueue"]["nodes"][0];
    assert_eq!(n["reports"], json!([{ "reason": "SPOILER", "count": 2 }]));
    assert_eq!(n["author"]["username"], "alice");

    // the author changes the text while the moderator reads the old one
    data(edit(&app, &alice, &c, "Outra coisa").await);
    assert_eq!(
        error_code(&decide(&app, &moderator, &c, 1, "KEEP").await),
        "CONFLICT"
    );
    data(decide(&app, &moderator, &c, 2, "KEEP").await);
    assert_eq!(
        queue(&app, &moderator, "PENDING").await["pendingCommentCount"],
        0
    );
    // decided: the same people do not bring it back
    data(flag(&app, &bruno, &c, "OTHER").await);
    assert_eq!(
        queue(&app, &moderator, "PENDING").await["pendingCommentCount"],
        0
    );

    // hidden: only the author still reads it, and cannot edit it
    data(decide(&app, &moderator, &c, 2, "HIDE").await);
    assert_eq!(
        list(&app, Some(&bruno), &ch).await["comments"]["nodes"],
        json!([])
    );
    let own = list(&app, Some(&alice), &ch).await["comments"]["nodes"][0].clone();
    assert_eq!(
        (&own["state"], &own["body"]),
        (&json!("HIDDEN"), &json!("Outra coisa"))
    );
    assert_eq!(error_code(&edit(&app, &alice, &c, "x").await), "NOT_FOUND");
    assert_eq!(
        error_code(&decide(&app, &moderator, &c, 2, "KEEP").await),
        "CONFLICT"
    );
    assert_eq!(
        queue(&app, &moderator, "HIDDEN").await["commentQueue"]["totalCount"],
        1
    );
    data(decide(&app, &moderator, &c, 2, "RESTORE").await);
    assert_eq!(list(&app, None, &ch).await["commentSpace"]["count"], 1);
    data(decide(&app, &moderator, &c, 2, "DELETE").await);
    assert_eq!(
        error_code(&decide(&app, &moderator, &c, 2, "RESTORE").await),
        "NOT_FOUND"
    );

    let trail: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE entity_type = 'comment' ORDER BY created_at, id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        trail,
        [
            "comment.kept",
            "comment.hidden",
            "comment.restored",
            "comment.deleted"
        ]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn banned_words_enter_the_queue(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let moderator = app.user_with_role("moderadora", "moderator").await;
    let ch = chapter(&app).await;
    let word = "mutation($w: String!) { addBannedWord(word: $w) { bannedWords } }";
    let r = app.as_user(&alice, word, json!({ "w": "pântano" })).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    let r = app.as_user(&moderator, word, json!({ "w": "!!!" })).await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    // the same word with other accents is the same word
    data(
        app.as_user(&moderator, word, json!({ "w": "Pântano" }))
            .await,
    );
    let r = data(
        app.as_user(&moderator, word, json!({ "w": "pantano" }))
            .await,
    );
    assert_eq!(r["addBannedWord"]["bannedWords"], json!(["Pântano"]));

    // published at once, and in the queue
    let c = added(&app, &alice, &ch, None, "que PANTANO!").await;
    let fine = added(&app, &alice, &ch, None, "pantanoso").await;
    assert_eq!(list(&app, None, &ch).await["commentSpace"]["count"], 2);
    let q = queue(&app, &moderator, "PENDING").await;
    assert_eq!(q["pendingCommentCount"], 1);
    assert_eq!(q["commentQueue"]["nodes"][0]["id"], c.as_str());
    assert_eq!(q["commentQueue"]["nodes"][0]["words"], json!(["Pântano"]));

    // fixed by the author: nothing left to decide; written in an edit: enters
    data(edit(&app, &alice, &c, "que lugar!").await);
    data(edit(&app, &alice, &fine, "um pântano").await);
    let q = queue(&app, &moderator, "PENDING").await;
    assert_eq!(q["pendingCommentCount"], 1);
    assert_eq!(q["commentQueue"]["nodes"][0]["id"], fine.as_str());

    let rm = "mutation($w: String!) { removeBannedWord(word: $w) { bannedWords } }";
    let r = data(app.as_user(&moderator, rm, json!({ "w": "Pântano" })).await);
    assert_eq!(r["removeBannedWord"]["bannedWords"], json!([]));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn suspended_people_and_closed_sections(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let moderator = app.user_with_role("moderadora", "moderator").await;
    let ch = chapter(&app).await;
    let c = added(&app, &alice, &ch, None, "oi").await;
    let id_of = |name: &str| {
        let (pool, name) = (app.pool.clone(), name.to_string());
        async move {
            sqlx::query_scalar::<_, String>("SELECT id::text FROM users WHERE username = $1")
                .bind(name)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    let (alice_id, moderator_id) = (id_of("alice").await, id_of("moderadora").await);
    let suspend = "mutation($u: ID!, $d: Int) { suspendCommenter(userId: $u, days: $d, reason: \"ofensas\") }";
    let own = app
        .as_user(&moderator, suspend, json!({ "u": moderator_id }))
        .await;
    assert_eq!(error_code(&own), "FORBIDDEN");
    let bad = app
        .as_user(&moderator, suspend, json!({ "u": alice_id, "d": 0 }))
        .await;
    assert_eq!(error_code(&bad), "BAD_USER_INPUT");
    data(
        app.as_user(&moderator, suspend, json!({ "u": alice_id, "d": 7 }))
            .await,
    );
    assert_eq!(
        error_code(&add(&app, &alice, &ch, None, "x").await),
        "FORBIDDEN"
    );
    assert_eq!(error_code(&edit(&app, &alice, &c, "x").await), "FORBIDDEN");
    assert!(list(&app, Some(&alice), &ch).await["commentSpace"]["suspension"]["until"].is_string());
    // it ends by itself
    sqlx::query("UPDATE comment_suspensions SET until = now() - interval '1 minute'")
        .execute(&app.pool)
        .await
        .unwrap();
    added(&app, &alice, &ch, None, "voltei").await;
    // or when lifted
    data(
        app.as_user(&moderator, suspend, json!({ "u": alice_id }))
            .await,
    );
    let lift = "mutation($u: ID!) { unsuspendCommenter(userId: $u) }";
    data(
        app.as_user(&moderator, lift, json!({ "u": alice_id }))
            .await,
    );
    added(&app, &alice, &ch, None, "de novo").await;

    let set = "mutation($w: ID, $e: Boolean!) { setCommentsEnabled(workId: $w, enabled: $e) }";
    let denied = app.as_user(&alice, set, json!({ "e": false })).await;
    assert_eq!(error_code(&denied), "FORBIDDEN");
    for work in [Some(WORK), None] {
        data(
            app.as_user(&moderator, set, json!({ "w": work, "e": false }))
                .await,
        );
        let l = list(&app, Some(&alice), &ch).await;
        assert_eq!(l["commentSpace"]["enabled"], false);
        assert_eq!(l["comments"]["nodes"], json!([]));
        assert_eq!(
            error_code(&add(&app, &alice, &ch, None, "x").await),
            "CONFLICT"
        );
        data(
            app.as_user(&moderator, set, json!({ "w": work, "e": true }))
                .await,
        );
        assert_eq!(list(&app, None, &ch).await["comments"]["totalCount"], 3);
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn at_the_same_time(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let ana = app.user_with_role("ana", "moderator").await;
    let rui = app.user_with_role("rui", "moderator").await;
    let ch = chapter(&app).await;

    // a reply against the removal of its comment: never a reply left behind a
    // comment that was already gone when it was written
    let c = added(&app, &alice, &ch, None, "oi").await;
    let (reply, _) = tokio::join!(
        add(&app, &bruno, &ch, Some(&c), "resposta"),
        app.as_user(
            &alice,
            "mutation($id: ID!) { deleteComment(id: $id) }",
            json!({ "id": c })
        ),
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM comments WHERE parent_id IS NOT NULL")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(n, i64::from(reply["errors"].is_null()));

    // two moderators: hide wins over keep, whatever the order
    let c = added(&app, &alice, &ch, None, "polêmica").await;
    data(flag(&app, &bruno, &c, "OFFENSIVE").await);
    let (hide, _) = tokio::join!(
        decide(&app, &ana, &c, 1, "HIDE"),
        decide(&app, &rui, &c, 1, "KEEP")
    );
    data(hide);
    let hidden: bool =
        sqlx::query_scalar("SELECT hidden_at IS NOT NULL FROM comments WHERE id = $1::uuid")
            .bind(&c)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(hidden);

    // the sending limit
    let mut codes = Vec::new();
    for i in 0..12 {
        let r = add(&app, &bruno, &ch, None, &format!("mensagem {i}")).await;
        if !r["errors"].is_null() {
            codes.push(error_code(&r));
        }
    }
    assert!(!codes.is_empty() && codes.iter().all(|c| c == "RATE_LIMITED"));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn answers_ring_the_bell(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let ch = chapter(&app).await;
    let first = added(&app, &alice, &ch, None, "Que final").await;
    let q = "{ unreadNotificationCount myNotifications { totalCount nodes { kind actor commentId chapter { id } work { id } list { id } } } }";
    let bell = async |s: &Session| data(app.as_user(s, q, json!({})).await);

    // one's own answer is no news
    added(&app, &alice, &ch, Some(&first), "Aliás…").await;
    let r1 = added(&app, &bruno, &ch, Some(&first), "Concordo").await;
    let b = bell(&alice).await;
    assert_eq!(b["unreadNotificationCount"], 1);
    let n = &b["myNotifications"]["nodes"][0];
    assert_eq!(
        (&n["kind"], &n["commentId"]),
        (&json!("COMMENT_REPLY"), &json!(first))
    );
    assert_eq!(
        (&n["chapter"]["id"], &n["work"]["id"]),
        (&json!(ch), &json!(WORK))
    );
    assert!(n["actor"].is_string());
    assert_eq!(bell(&bruno).await["myNotifications"]["totalCount"], 0);
    let one = "query($id: ID!) { comment(id: $id) { body mine } }";
    let c = data(app.as_user(&alice, one, json!({ "id": first })).await);
    assert_eq!(c["comment"], json!({ "body": "Que final", "mine": true }));

    // a hidden answer takes its notice along
    data(decide(&app, &moderator, &r1, 1, "HIDE").await);
    assert_eq!(bell(&alice).await["unreadNotificationCount"], 0);
    let c = data(app.as_user(&alice, one, json!({ "id": r1 })).await);
    assert!(c["comment"].is_null());
    data(decide(&app, &moderator, &r1, 1, "RESTORE").await);
    assert_eq!(bell(&alice).await["unreadNotificationCount"], 1);

    // off in the work: listed for who can turn it on again
    let set = "mutation($w: ID, $e: Boolean!) { setCommentsEnabled(workId: $w, enabled: $e) }";
    data(
        app.as_user(&moderator, set, json!({ "w": WORK, "e": false }))
            .await,
    );
    assert_eq!(bell(&alice).await["unreadNotificationCount"], 0);
    let off = "{ commentSettings { disabledWorks { id } } }";
    let s = data(app.as_user(&moderator, off, json!({})).await);
    assert_eq!(
        s["commentSettings"]["disabledWorks"],
        json!([{ "id": WORK }])
    );
    data(
        app.as_user(&moderator, set, json!({ "w": WORK, "e": true }))
            .await,
    );

    // turned off by the person
    let prefs = "{ notificationPreferences { topic channel enabled } }";
    let p = data(app.as_user(&alice, prefs, json!({})).await);
    assert_eq!(
        p["notificationPreferences"],
        json!([
            { "topic": "COMMENT_REPLY", "channel": "BELL", "enabled": true },
            { "topic": "NEW_LIST", "channel": "BELL", "enabled": true }
        ])
    );
    assert_eq!(
        error_code(&app.gql(prefs, json!({})).await),
        "UNAUTHENTICATED"
    );
    let choose = "mutation($e: Boolean!) { setNotificationPreference(topic: COMMENT_REPLY, channel: BELL, enabled: $e) }";
    data(app.as_user(&alice, choose, json!({ "e": false })).await);
    added(&app, &bruno, &ch, Some(&first), "De novo").await;
    assert_eq!(bell(&alice).await["myNotifications"]["totalCount"], 1);
    data(app.as_user(&alice, choose, json!({ "e": true })).await);
    added(&app, &bruno, &ch, Some(&first), "Mais uma").await;
    assert_eq!(bell(&alice).await["myNotifications"]["totalCount"], 2);
}
