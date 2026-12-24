//! Requests of copyright holders: from the form to what comes back.

use crate::common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const CLAIM: &str = "mutation($i: CopyrightClaimInput!) { claimCopyright(input: $i) }";
const CONFIRM: &str = "mutation($t: String!) { confirmCopyrightClaim(token: $t) { number dueAt } }";
const LIST: &str = "query($s: CopyrightClaimStatus) { waitingClaimCount copyrightClaims(status: $s) { totalCount nodes { id number claimant email workTitle chapterCount status answer answeredAt contest contested } } }";
const DECIDE: &str = "mutation($id: ID!, $d: Boolean!, $a: String!) { decideCopyrightClaim(id: $id, takeDown: $d, answer: $a) { status answeredAt } }";
const SETTLE: &str = "mutation($id: ID!, $b: Boolean!, $a: String!) { settleCopyrightClaim(id: $id, bringBack: $b, answer: $a) { status contested } }";
const REASON: &str = "Um motivo bem explicado.";

async fn slug(app: &TestApp) -> String {
    sqlx::query_scalar("SELECT slug FROM works WHERE id = $1::uuid")
        .bind(WORK)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn input(app: &TestApp, chapters: &str) -> Value {
    json!({ "claimant": "Editora Exemplo", "email": "Legal@Example.com", "role": "HOLDER",
        "workSlug": slug(app).await, "chapters": chapters, "declares": true,
        "proof": "Somos a editora original, veja https://example.com/obra" })
}

/// The code in the last e-mail sent.
fn token(app: &TestApp) -> String {
    let body = app.mailer.sent().last().unwrap().body.clone();
    let start = body.find("#confirmar=").unwrap() + "#confirmar=".len();
    body[start..].split_whitespace().next().unwrap().to_string()
}

/// A confirmed request; returns its id.
async fn confirmed(app: &TestApp, admin: &Session, chapters: &str) -> String {
    let i = input(app, chapters).await;
    data(app.gql(CLAIM, json!({ "i": i })).await);
    let t = token(app);
    let c = data(app.gql(CONFIRM, json!({ "t": t })).await);
    assert!(c["confirmCopyrightClaim"]["dueAt"].is_string());
    list(app, admin, Value::Null).await["nodes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn list(app: &TestApp, admin: &Session, status: Value) -> Value {
    data(app.as_user(admin, LIST, json!({ "s": status })).await)["copyrightClaims"].clone()
}

/// Whether readers see the work, and how many chapters.
async fn public(app: &TestApp) -> Option<i64> {
    let q = "query($id: ID!) { work(id: $id) { chapters { totalCount } } }";
    let d = data(app.gql(q, json!({ "id": WORK })).await);
    d["work"]["chapters"]["totalCount"].as_i64()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_form_and_its_confirmation(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;

    for (field, value) in [
        ("claimant", json!(" ")),
        ("email", json!("nada")),
        ("role", json!("REPRESENTATIVE")), // without the holder
        ("proof", json!("é minha")),
        ("declares", json!(false)),
        ("chapters", json!("um a três")),
        ("chapters", json!("9999")),
    ] {
        let mut i = input(&app, "").await;
        i[field] = value;
        let res = app.gql(CLAIM, json!({ "i": i })).await;
        assert_eq!(error_code(&res), "BAD_USER_INPUT", "{field}");
    }
    let mut i = input(&app, "").await;
    i["workSlug"] = json!("nao-existe");
    assert_eq!(
        error_code(&app.gql(CLAIM, json!({ "i": i })).await),
        "NOT_FOUND"
    );
    assert!(app.mailer.sent().is_empty());

    // unconfirmed: nobody sees it, and what was typed is not in the e-mail
    let i = input(&app, "1").await;
    data(app.gql(CLAIM, json!({ "i": i })).await);
    let mail = app.mailer.sent().pop().unwrap();
    assert_eq!(mail.to, "legal@example.com");
    assert!(!mail.body.contains("Exemplo"));
    assert_eq!(list(&app, &admin, Value::Null).await["totalCount"], 0);
    assert_eq!(
        list(&app, &admin, json!("UNCONFIRMED")).await["totalCount"],
        0
    );

    // the link works once, and tells who decides
    let t = token(&app);
    let c = data(app.gql(CONFIRM, json!({ "t": t })).await);
    assert!(c["confirmCopyrightClaim"]["number"].is_i64());
    let again = data(app.gql(CONFIRM, json!({ "t": t })).await);
    assert!(again["confirmCopyrightClaim"].is_null());
    let to: Vec<String> = app.mailer.sent().into_iter().map(|m| m.to).collect();
    assert_eq!(to.len(), 2);
    assert!(to[1].starts_with("chefe"));
    let l = list(&app, &admin, Value::Null).await;
    assert_eq!(l["nodes"][0]["claimant"], "Editora Exemplo");
    assert_eq!(l["nodes"][0]["chapterCount"], 1);

    // the data of who asked is only for who decides
    for s in [&editor, &app.register("alice").await] {
        let res = app.as_user(s, LIST, json!({})).await;
        assert_eq!(error_code(&res), "FORBIDDEN");
    }

    // three an hour to the same address
    let i = input(&app, "").await;
    data(app.gql(CLAIM, json!({ "i": i })).await);
    data(app.gql(CLAIM, json!({ "i": i })).await);
    let res = app.gql(CLAIM, json!({ "i": i })).await;
    assert_eq!(error_code(&res), "RATE_LIMITED");

    // an old link does not work, and the request is erased
    sqlx::query("UPDATE copyright_claims SET created_at = now() - interval '4 days' WHERE status = 'unconfirmed'")
        .execute(&app.pool).await.unwrap();
    let c = data(app.gql(CONFIRM, json!({ "t": token(&app) })).await);
    assert!(c["confirmCopyrightClaim"].is_null());
    app.app.forget_old_access().await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM copyright_claims")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(left, 1);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_work_goes_down_and_comes_back(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let alice = app.register("alice").await;
    let before = public(&app).await;
    assert!(before.is_some());
    // she used coins on a chapter that is free by now
    sqlx::query(
        "WITH c AS (SELECT id FROM chapters WHERE work_id = $2::uuid AND publication_status = 'published' LIMIT 1), \
         u AS (INSERT INTO chapter_unlocks (user_id, chapter_id, bought, given) SELECT $1::uuid, id, 3, 1 FROM c) \
         INSERT INTO coin_entries (user_id, kind, bought, given) VALUES ($1::uuid, 'courtesy', 0, 5)",
    )
    .bind(&alice.user_id)
    .bind(WORK)
    .execute(&app.pool)
    .await
    .unwrap();

    let id = confirmed(&app, &admin, "").await;
    let decide = |s, down: bool, answer: &str| {
        app.as_user(s, DECIDE, json!({ "id": id, "d": down, "a": answer }))
    };
    assert_eq!(error_code(&decide(&editor, true, "").await), "FORBIDDEN");
    assert_eq!(
        error_code(&decide(&admin, false, "não").await),
        "BAD_USER_INPUT"
    );
    let d = data(decide(&admin, true, "").await);
    assert_eq!(d["decideCopyrightClaim"]["status"], "UPHELD");
    assert!(d["decideCopyrightClaim"]["answeredAt"].is_string());
    assert_eq!(error_code(&decide(&admin, true, "").await), "CONFLICT");
    let mail = app.mailer.sent().pop().unwrap();
    assert_eq!(mail.to, "legal@example.com");
    assert!(mail.body.contains("Retiramos do ar"));

    // gone, and the coins are back
    assert_eq!(public(&app).await, None);
    let coins = data(
        app.as_user(&alice, "{ myCoins { balance { total } } }", json!({}))
            .await,
    );
    assert_eq!(coins["myCoins"]["balance"]["total"], 9);

    // no other way publishes it, not even through the trash
    let publish = "mutation($id: ID!) { publishWork(id: $id) { id } }";
    let res = app.as_user(&admin, publish, json!({ "id": WORK })).await;
    assert_eq!(error_code(&res), "CONFLICT");
    for m in ["deleteWork", "restoreWork"] {
        let q = format!("mutation($id: ID!) {{ {m}(id: $id) {{ id }} }}");
        data(app.as_user(&admin, &q, json!({ "id": WORK })).await);
    }
    let res = app.as_user(&editor, publish, json!({ "id": WORK })).await;
    assert_eq!(error_code(&res), "CONFLICT");

    // who publishes sees no data of who asked, and contests once
    let q = "query($w: ID!) { takedowns(workId: $w) { id number chapters contest contestAnswer } }";
    let t = data(app.as_user(&editor, q, json!({ "w": WORK })).await)["takedowns"][0].clone();
    assert_eq!(t["id"], json!(id));
    assert_eq!(
        error_code(&app.as_user(&alice, q, json!({ "w": WORK })).await),
        "FORBIDDEN"
    );
    let contest =
        "mutation($id: ID!) { contestTakedown(id: $id, text: \"Temos o contrato assinado.\") { contest } }";
    data(app.as_user(&editor, contest, json!({ "id": id })).await);
    let res = app.as_user(&editor, contest, json!({ "id": id })).await;
    assert_eq!(error_code(&res), "CONFLICT");
    assert_eq!(
        list(&app, &admin, Value::Null).await["nodes"][0]["contested"],
        true
    );

    // kept down, and later brought back as it was
    let settle =
        |back: bool| app.as_user(&admin, SETTLE, json!({ "id": id, "b": back, "a": REASON }));
    let s = data(settle(false).await);
    assert_eq!(
        s["settleCopyrightClaim"],
        json!({ "status": "UPHELD", "contested": false })
    );
    assert_eq!(public(&app).await, None);
    assert_eq!(error_code(&settle(false).await), "CONFLICT");
    data(settle(true).await);
    assert_eq!(public(&app).await, before);

    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE entity_type = 'copyright_claim' ORDER BY created_at, id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        actions,
        ["taken_down", "contested", "kept_down", "restored"].map(|a| format!("copyright.{a}"))
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn chapters_down_for_two_requests(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    sqlx::query("UPDATE chapters SET page_count = 1")
        .execute(&app.pool)
        .await
        .unwrap();
    let before = public(&app).await.unwrap();
    assert!(before >= 2, "the seed has {before} chapters");

    let first = confirmed(&app, &admin, "1-2").await;
    let second = confirmed(&app, &admin, "1").await;
    // refused at first, accepted later
    let v = |id: &str, down: bool| json!({ "id": id, "d": down, "a": REASON });
    data(app.as_user(&admin, DECIDE, v(&first, false)).await);
    assert_eq!(public(&app).await, Some(before));
    data(app.as_user(&admin, DECIDE, v(&first, true)).await);
    assert_eq!(public(&app).await, Some(before - 2));
    data(app.as_user(&admin, DECIDE, v(&second, true)).await);

    let chapter: String = sqlx::query_scalar(
        "SELECT id::text FROM chapters WHERE work_id = $1::uuid AND number = 1 AND taken_down",
    )
    .bind(WORK)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    for q in [
        "mutation($id: ID!) { publishChapter(id: $id) { id } }",
        "mutation($id: ID!) { scheduleChapter(id: $id, at: \"2099-01-01T00:00:00Z\") { id } }",
    ] {
        let res = app.as_user(&admin, q, json!({ "id": chapter })).await;
        assert_eq!(error_code(&res), "CONFLICT", "{q}");
        assert_eq!(res["errors"][0]["message"], "taken down for copyright");
    }

    // chapter 1 stays down while the other request holds it
    let back = |id: &str| json!({ "id": id, "b": true, "a": REASON });
    data(app.as_user(&admin, SETTLE, back(&first)).await);
    assert_eq!(public(&app).await, Some(before - 1));
    // it was already down for the second: back to a draft that can be published
    data(app.as_user(&admin, SETTLE, back(&second)).await);
    assert_eq!(public(&app).await, Some(before - 1));
    let q = "mutation($id: ID!) { publishChapter(id: $id) { id } }";
    data(app.as_user(&admin, q, json!({ "id": chapter })).await);
    assert_eq!(public(&app).await, Some(before));
}
