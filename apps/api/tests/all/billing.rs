//! Paid access: buying, giving up, renewing and chapters for subscribers.

use crate::common::{data, error_code, Session, TestApp};
use axum::{body::Body, http::Request};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

/// Seeded published work.
const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const MINE: &str = "{ mySubscription { accessUntil renewal { id } orders { id status checkoutUrl canRegret isRenewal } } }";

async fn call(app: &TestApp, s: &Session, query: &str, variables: Value) -> Value {
    data(app.as_user(s, query, variables).await)
}

fn settings(open: bool, document: &str) -> Value {
    json!({ "i": { "salesEnabled": open, "sellerName": "Fulano de Tal", "sellerDocument": document,
        "sellerAddress": "Rua A, 1, São Paulo", "sellerEmail": "vendas@example.com" } })
}
const SAVE: &str =
    "mutation($i: BillingSettingsInput!) { saveBillingSettings(input: $i) { salesEnabled } }";

async fn plan(app: &TestApp, admin: &Session, name: &str, days: i32, cents: i32) -> String {
    let q = "mutation($i: PlanInput!) { savePlan(input: $i) { id } }";
    let i = json!({ "name": name, "days": days, "priceCents": cents, "isActive": true });
    let d = call(app, admin, q, json!({ "i": i })).await;
    d["savePlan"]["id"].as_str().unwrap().to_string()
}

/// Sales on, with a plan of 30 days.
async fn shop(app: &TestApp) -> (Session, String) {
    let admin = app.user_with_role("chefe", "admin").await;
    let id = plan(app, &admin, "30 dias", 30, 990).await;
    call(app, &admin, SAVE, settings(true, "529.982.247-25")).await;
    (admin, id)
}

async fn buy(app: &TestApp, s: &Session, plan: &str, renew: bool) -> Value {
    let q = "mutation($p: ID!, $r: Boolean!) { buy(planId: $p, renew: $r, acceptsTerms: true) { id status checkoutUrl priceCents } }";
    call(app, s, q, json!({ "p": plan, "r": renew })).await["buy"].clone()
}

async fn check(app: &TestApp, s: &Session, order: &Value) -> Value {
    let q = "mutation($id: ID!) { checkOrder(id: $id) { status canRegret } }";
    call(app, s, q, json!({ "id": order["id"] })).await["checkOrder"].clone()
}

fn pay(app: &TestApp, order: &Value) {
    let id = order["id"].as_str().unwrap().parse().unwrap();
    app.payments.pay(id, None).unwrap();
}

async fn mine(app: &TestApp, s: &Session) -> Value {
    call(app, s, MINE, json!({})).await["mySubscription"].clone()
}

/// Days of access left, rounded.
async fn days_left(app: &TestApp, s: &Session) -> i64 {
    let d: Option<f64> = sqlx::query_scalar(
        "SELECT (EXTRACT(EPOCH FROM max(ends_at) - now()) / 86400)::float8 FROM access_periods \
         WHERE user_id = $1::uuid AND ends_at > now()",
    )
    .bind(&s.user_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let access = mine(app, s).await["accessUntil"].is_string();
    assert_eq!(access, d.is_some());
    d.unwrap_or_default().round() as i64
}

async fn sql(app: &TestApp, query: &'static str) {
    sqlx::query(query).execute(&app.pool).await.unwrap();
}

async fn new_chapter(app: &TestApp, admin: &Session, number: f64) -> String {
    let q =
        "mutation($w: ID!, $i: ChapterInputGql!) { createChapter(workId: $w, input: $i) { id } }";
    let i = json!({ "number": number, "title": "Novo" });
    let d = call(app, admin, q, json!({ "w": WORK, "i": i })).await;
    let id = d["createChapter"]["id"].as_str().unwrap().to_string();
    // only whether the page is shown matters
    sqlx::query(
        "WITH m AS (INSERT INTO media (id, kind, storage_key, content_type, byte_size, width, height, checksum_sha256) \
           VALUES (gen_random_uuid(), 'page', 'test/' || $1, 'image/png', 1, 1, 1, repeat('0', 64)) RETURNING id) \
         INSERT INTO pages (chapter_id, media_id, page_number) SELECT $1::uuid, id, 1 FROM m",
    )
    .bind(&id)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query("UPDATE chapters SET page_count = 1 WHERE id = $1::uuid")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();
    let q = "mutation($id: ID!) { publishChapter(id: $id) { id } }";
    call(app, admin, q, json!({ "id": id })).await;
    id
}

async fn early(app: &TestApp, admin: &Session, days: Value, authorized: bool) -> Value {
    let q = "mutation($w: ID!, $i: PaidChaptersInput) { setPaidChapters(workId: $w, input: $i) }";
    let i = match days {
        Value::Null => days,
        d => json!({ "days": d, "authorized": authorized }),
    };
    app.as_user(admin, q, json!({ "w": WORK, "i": i })).await
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn buying_and_giving_up(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let offer = "{ offer { open test regretDays plans { id } seller { document } } }";
    let d = data(app.gql(offer, json!({})).await);
    assert_eq!(d["offer"]["open"], false);
    let admin = app.user_with_role("chefe", "admin").await;
    let id = plan(&app, &admin, "30 dias", 30, 990).await;
    // a document is optional, but not a wrong one
    let r = app
        .as_user(&admin, SAVE, settings(true, "529.982.247-26"))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    let d = data(app.gql(offer, json!({})).await);
    assert_eq!(
        d["offer"],
        json!({ "open": false, "test": true, "regretDays": 7, "plans": [], "seller": null })
    );
    // sells without telling who, and nothing is shown
    let nobody = json!({ "i": { "salesEnabled": true, "sellerName": "", "sellerDocument": " ",
        "sellerAddress": "", "sellerEmail": "" } });
    call(&app, &admin, SAVE, nobody).await;
    let d = data(app.gql(offer, json!({})).await);
    assert_eq!(d["offer"]["open"], true);
    assert_eq!(d["offer"]["seller"], Value::Null);
    call(&app, &admin, SAVE, settings(true, "529.982.247-25")).await;
    let d = data(app.gql(offer, json!({})).await);
    assert_eq!(d["offer"]["plans"], json!([{ "id": id }]));
    assert_eq!(d["offer"]["seller"]["document"], "529.982.247-25");

    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let q = "mutation($p: ID!, $t: Boolean!) { buy(planId: $p, renew: false, acceptsTerms: $t) { id } }";
    let r = app.as_user(&alice, q, json!({ "p": id, "t": false })).await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    let r = app.gql(q, json!({ "p": id, "t": true })).await;
    assert_eq!(error_code(&r), "UNAUTHENTICATED");
    let r = app
        .as_user(&alice, q, json!({ "p": WORK, "t": true }))
        .await;
    assert_eq!(error_code(&r), "NOT_FOUND");

    // the same page while it is good; coming back without paying gives nothing
    let order = buy(&app, &alice, &id, false).await;
    assert_eq!(buy(&app, &alice, &id, false).await["id"], order["id"]);
    assert_eq!(app.payments.checkouts(), 1);
    assert_eq!(check(&app, &alice, &order).await["status"], "OPEN");
    assert_eq!(days_left(&app, &alice).await, 0);
    // of someone else
    let q = "mutation($id: ID!) { checkOrder(id: $id) { status } }";
    let r = app.as_user(&bruno, q, json!({ "id": order["id"] })).await;
    assert_eq!(error_code(&r), "NOT_FOUND");

    // paid: once, however many ask at the same time
    pay(&app, &order);
    tokio::join!(
        check(&app, &alice, &order),
        check(&app, &alice, &order),
        check(&app, &alice, &order),
        async { app.app.billing_upkeep().await.unwrap() }
    );
    assert_eq!(days_left(&app, &alice).await, 30);
    let mail = app.mailer.sent();
    assert_eq!(mail.len(), 1);
    assert!(mail[0].body.contains("R$ 9,90") && mail[0].body.contains("529.982.247-25"));

    // the next purchase goes after it
    let second = buy(&app, &alice, &id, false).await;
    assert_ne!(second["id"], order["id"]);
    pay(&app, &second);
    check(&app, &alice, &second).await;
    assert_eq!(days_left(&app, &alice).await, 60);

    // giving the first one up: the second moves to now
    let regret = "mutation($id: ID!) { regretOrder(id: $id) { status } }";
    let v = json!({ "id": order["id"] });
    let r = app.as_user(&bruno, regret, v.clone()).await;
    assert_eq!(error_code(&r), "NOT_FOUND");
    let (a, b) = tokio::join!(
        app.as_user(&alice, regret, v.clone()),
        app.as_user(&alice, regret, v.clone())
    );
    data(a);
    data(b);
    let d = call(&app, &alice, regret, v).await;
    assert_eq!(d["regretOrder"]["status"], "REFUNDED");
    assert_eq!(app.payments.refunds().len(), 1);
    assert_eq!(days_left(&app, &alice).await, 30);

    // too late for the other
    sql(
        &app,
        "UPDATE orders SET paid_at = paid_at - interval '7 days' WHERE status = 'paid'",
    )
    .await;
    let r = app
        .as_user(&alice, regret, json!({ "id": second["id"] }))
        .await;
    assert_eq!(error_code(&r), "CONFLICT");

    // the provider is down: no order without a page
    app.payments.fail(true);
    let q = "mutation($p: ID!) { buy(planId: $p, renew: false, acceptsTerms: true) { id } }";
    let r = app.as_user(&bruno, q, json!({ "p": id })).await;
    assert_eq!(error_code(&r), "CONFLICT");
    assert_eq!(mine(&app, &bruno).await["orders"], json!([]));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn odd_payments(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let (admin, id) = shop(&app).await;
    let alice = app.register("alice").await;
    let notice = async |id: &str, signature: &str| {
        let req = Request::post(format!("/payments/notice?data.id={id}&type=payment"))
            .header("x-signature", signature)
            .body(Body::from("{}"))
            .unwrap();
        let res = app.router.clone().oneshot(req).await.unwrap();
        res.status().as_u16()
    };

    // the wrong amount goes back
    let order = buy(&app, &alice, &id, false).await;
    let uuid = order["id"].as_str().unwrap().parse().unwrap();
    app.payments.pay(uuid, Some(1)).unwrap();
    assert_eq!(check(&app, &alice, &order).await["status"], "REFUNDED");
    assert_eq!(days_left(&app, &alice).await, 0);
    assert_eq!(app.payments.refunds().len(), 1);

    // paid twice: one goes back
    let order = buy(&app, &alice, &id, true).await;
    pay(&app, &order);
    pay(&app, &order);
    check(&app, &alice, &order).await;
    assert_eq!(app.payments.refunds().len(), 2);
    assert_eq!(days_left(&app, &alice).await, 30);

    // a dispute at the provider ends the access; only a signed notice counts
    let payment: String =
        sqlx::query_scalar("SELECT payment_ref FROM orders WHERE status = 'paid'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    app.payments
        .take_back(order["id"].as_str().unwrap().parse().unwrap());
    assert_eq!(notice(&payment, "x").await, 401);
    assert_eq!(days_left(&app, &alice).await, 30);
    app.payments.fail(true);
    assert_eq!(notice(&payment, "pretend").await, 500);
    app.payments.fail(false);
    assert_eq!(notice(&payment, "pretend").await, 200);
    assert_eq!(notice("999", "pretend").await, 200);
    assert_eq!(days_left(&app, &alice).await, 0);
    assert!(mine(&app, &alice).await["renewal"].is_null());

    // a refund that fails is tried again; the access ends at once
    let order = buy(&app, &alice, &id, false).await;
    pay(&app, &order);
    check(&app, &alice, &order).await;
    app.payments.fail(true);
    let q = "mutation($id: ID!, $r: String!) { refundOrder(id: $id, reason: $r) { status } }";
    let v = json!({ "id": order["id"], "r": "cobrança errada" });
    let r = app.as_user(&alice, q, v.clone()).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    let d = call(&app, &admin, q, v).await;
    assert_eq!(d["refundOrder"]["status"], "REFUNDING");
    assert_eq!(days_left(&app, &alice).await, 0);
    app.payments.fail(false);
    sql(&app, "UPDATE orders SET next_check_at = now()").await;
    app.app.billing_upkeep().await.unwrap();
    let sales = "query($s: String) { sales(search: $s) { totalCount nodes { username refundReason payment order { status } } } }";
    let d = call(&app, &admin, sales, json!({ "s": "alice" })).await;
    let last = &d["sales"]["nodes"][0];
    assert_eq!(last["order"]["status"], "REFUNDED");
    assert_eq!(last["refundReason"], "cobrança errada");
    let d = call(&app, &admin, sales, json!({ "s": payment })).await;
    assert_eq!(d["sales"]["totalCount"], 1);

    // a late payment still counts; the account can go, the sale stays
    let order = buy(&app, &alice, &id, false).await;
    sql(&app, "UPDATE orders SET status = 'expired', expires_at = now() - interval '2 hours' WHERE status = 'open'").await;
    pay(&app, &order);
    sql(&app, "UPDATE orders SET next_check_at = now()").await;
    let uuid = order["id"].as_str().unwrap().parse().unwrap();
    let p = infrastructure::payments::Payments::of_order(&*app.payments, uuid)
        .await
        .unwrap();
    assert_eq!(notice(&p[0].reference, "pretend").await, 200);
    assert_eq!(days_left(&app, &alice).await, 30);
    sqlx::query("DELETE FROM users WHERE id = $1::uuid")
        .bind(&alice.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
    let d = call(&app, &admin, sales, json!({})).await;
    assert!(d["sales"]["nodes"][0]["username"].is_null());
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn renewing(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let (admin, id) = shop(&app).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    for (who, renew) in [(&alice, true), (&bruno, false)] {
        let order = buy(&app, who, &id, renew).await;
        pay(&app, &order);
        check(&app, who, &order).await;
    }
    app.app.billing_upkeep().await.unwrap();
    assert_eq!(
        mine(&app, &alice).await["orders"].as_array().unwrap().len(),
        1
    );

    // near the end: everyone is told once, the next charge is ready for who asked
    sql(&app, "UPDATE access_periods SET starts_at = starts_at - interval '26 days', ends_at = ends_at - interval '26 days'").await;
    app.payments.fail(true);
    app.app.billing_upkeep().await.unwrap();
    app.payments.fail(false);
    tokio::join!(async { app.app.billing_upkeep().await.unwrap() }, async {
        app.app.billing_upkeep().await.unwrap()
    });
    app.app.billing_upkeep().await.unwrap();
    let bell = "{ myNotifications { nodes { kind } } }";
    for (who, orders) in [(&alice, 2), (&bruno, 1)] {
        let d = call(&app, who, bell, json!({})).await;
        assert_eq!(
            d["myNotifications"]["nodes"],
            json!([{ "kind": "ACCESS_ENDING" }])
        );
        assert_eq!(
            mine(&app, who).await["orders"].as_array().unwrap().len(),
            orders
        );
    }
    let next = mine(&app, &alice).await["orders"][0].clone();
    assert_eq!(
        (&next["status"], &next["isRenewal"]),
        (&json!("OPEN"), &json!(true))
    );
    // paying it adds to what is left, and the renewal goes on
    pay(&app, &next);
    check(&app, &alice, &next).await;
    assert_eq!(days_left(&app, &alice).await, 34);
    assert_eq!(mine(&app, &alice).await["renewal"]["id"], json!(id));

    // off, and a plan not sold any more
    let q = "mutation($p: ID) { setRenewal(planId: $p) }";
    call(&app, &alice, q, json!({ "p": null })).await;
    assert!(mine(&app, &alice).await["renewal"].is_null());
    let save = "mutation($i: PlanInput!) { savePlan(input: $i) { id } }";
    let i =
        json!({ "id": id, "name": "30 dias", "days": 30, "priceCents": 1990, "isActive": false });
    call(&app, &admin, save, json!({ "i": i })).await;
    let r = app.as_user(&alice, q, json!({ "p": id })).await;
    assert_eq!(error_code(&r), "NOT_FOUND");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn chapters_for_subscribers_first(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let (admin, id) = shop(&app).await;
    let alice = app.register("alice").await;
    let q = "query($id: ID!) { chapter(id: $id) { locked freeAt pages { number } } }";
    let see = async |s: Option<&Session>, c: &str| {
        let r = app
            .gql_with(q, json!({ "id": c }), s.map(|s| s.access.as_str()))
            .await;
        let c = data(r)["chapter"].clone();
        let pages = c["pages"].as_array().unwrap().len();
        // the pages are what it is about
        assert_eq!(c["locked"] == true, pages == 0);
        c["locked"] == true
    };
    let before = new_chapter(&app, &admin, 10.0).await;
    let r = early(&app, &admin, json!(7), false).await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    data(early(&app, &admin, json!(7), true).await);
    let c = new_chapter(&app, &admin, 11.0).await;
    assert!(!see(None, &before).await);
    assert!(see(None, &c).await && see(Some(&alice), &c).await);
    assert!(!see(Some(&admin), &c).await);

    let order = buy(&app, &alice, &id, false).await;
    pay(&app, &order);
    check(&app, &alice, &order).await;
    assert!(!see(Some(&alice), &c).await);
    sql(&app, "UPDATE access_periods SET starts_at = now() - interval '2 days', ends_at = now() - interval '1 second'").await;
    assert!(see(Some(&alice), &c).await);

    // courtesy
    let give = "mutation($u: String!) { grantCourtesy(username: $u, days: 3, note: \"imprensa\") }";
    let r = app.as_user(&alice, give, json!({ "u": "alice" })).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    call(&app, &admin, give, json!({ "u": "Alice" })).await;
    assert_eq!(days_left(&app, &alice).await, 3);
    assert!(!see(Some(&alice), &c).await);
    let d = call(&app, &admin, "{ courtesies { id username note } billingTotals { subscribers courtesies sales receivedCents } }", json!({})).await;
    assert_eq!(
        d["billingTotals"],
        json!({ "subscribers": 1, "courtesies": 1, "sales": 1, "receivedCents": 990 })
    );
    let q2 = "mutation($id: ID!) { endCourtesy(id: $id) }";
    call(&app, &admin, q2, json!({ "id": d["courtesies"][0]["id"] })).await;
    assert!(see(Some(&alice), &c).await);

    // by itself after the days, by hand, and for the whole work
    sqlx::query("UPDATE chapters SET free_at = now() - interval '1 second' WHERE id = $1::uuid")
        .bind(&c)
        .execute(&app.pool)
        .await
        .unwrap();
    assert!(!see(None, &c).await);
    let c = new_chapter(&app, &admin, 12.0).await;
    assert!(see(None, &c).await);
    let q3 = "mutation($id: ID!) { freeChapter(id: $id) }";
    call(&app, &admin, q3, json!({ "id": c })).await;
    assert!(!see(None, &c).await);
    let c = new_chapter(&app, &admin, 13.0).await;
    data(early(&app, &admin, json!(null), false).await);
    assert!(!see(None, &c).await);

    // the panel is for who may
    let editor = app.user_with_role("edita", "editor").await;
    for q in [
        "{ billingSettings { salesEnabled } }",
        "{ plans { id } }",
        "{ billingTotals { sales } }",
        "{ sales { totalCount } }",
        "{ courtesies { id } }",
    ] {
        let r = app.as_user(&editor, q, json!({})).await;
        assert_eq!(error_code(&r), "FORBIDDEN", "{q}");
    }
    let r = early(&app, &editor, json!(7), true).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
}

// ----- coins -----------------------------------------------------------------------

async fn package(app: &TestApp, admin: &Session, coins: i32, cents: i32) -> String {
    let q = "mutation($i: CoinPackageInput!) { saveCoinPackage(input: $i) { id } }";
    let i = json!({ "name": format!("{coins} moedas"), "coins": coins, "priceCents": cents, "isActive": true });
    let d = call(app, admin, q, json!({ "i": i })).await;
    d["saveCoinPackage"]["id"].as_str().unwrap().to_string()
}

/// How the new chapters of the work are sold.
async fn sell(app: &TestApp, admin: &Session, days: Value, coins: Value) {
    let q = "mutation($w: ID!, $i: PaidChaptersInput) { setPaidChapters(workId: $w, input: $i) }";
    let i = json!({ "days": days, "coins": coins, "authorized": true });
    call(app, admin, q, json!({ "w": WORK, "i": i })).await;
}

/// Buys and pays.
async fn buy_coins(app: &TestApp, s: &Session, package: &str) -> Value {
    let q = "mutation($p: ID!) { buyCoins(packageId: $p, acceptsTerms: true) { id checkoutUrl coins days } }";
    let order = call(app, s, q, json!({ "p": package })).await["buyCoins"].clone();
    pay(app, &order);
    check(app, s, &order).await;
    order
}

async fn coins(app: &TestApp, s: &Session) -> (i64, i64) {
    let d = call(
        app,
        s,
        "{ myCoins { balance { total bought given } } }",
        json!({}),
    )
    .await;
    let b = &d["myCoins"]["balance"];
    let (bought, given) = (b["bought"].as_i64().unwrap(), b["given"].as_i64().unwrap());
    assert_eq!(b["total"], bought + given);
    (bought, given)
}

async fn give(app: &TestApp, admin: &Session, coins: i32) -> Value {
    let q = "mutation($c: Int!) { adjustCoins(username: \"alice\", coins: $c, note: \"teste\") { total } }";
    app.as_user(admin, q, json!({ "c": coins })).await
}

const UNLOCK: &str = "mutation($id: ID!, $c: Int!) { unlockChapter(id: $id, coins: $c) { balance { total } chapter { locked pages { number } } } }";

async fn unlock(app: &TestApp, s: &Session, chapter: &str, coins: i32) -> Value {
    app.as_user(s, UNLOCK, json!({ "id": chapter, "c": coins }))
        .await
}

async fn see(app: &TestApp, s: Option<&Session>, chapter: &str) -> Value {
    let q = "query($id: ID!) { chapter(id: $id) { locked paid freeAt coins pages { number } } }";
    let r = app
        .gql_with(q, json!({ "id": chapter }), s.map(|s| s.access.as_str()))
        .await;
    let c = data(r)["chapter"].clone();
    assert_eq!(
        c["locked"] == true,
        c["pages"].as_array().unwrap().is_empty()
    );
    c
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn chapters_opened_with_coins(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let (admin, plan) = shop(&app).await;
    let pack = package(&app, &admin, 10, 500).await;
    sell(&app, &admin, json!(null), json!(4)).await;
    let c = new_chapter(&app, &admin, 11.0).await;
    let alice = app.register("alice").await;
    let v = see(&app, Some(&alice), &c).await;
    assert_eq!(
        v,
        json!({ "locked": true, "paid": true, "freeAt": null, "coins": 4, "pages": [] })
    );
    assert_eq!(see(&app, None, &c).await["locked"], true);

    // without an account, without coins
    let r = app.gql(UNLOCK, json!({ "id": c, "c": 4 })).await;
    assert_eq!(error_code(&r), "UNAUTHENTICATED");
    assert_eq!(error_code(&unlock(&app, &alice, &c, 4).await), "CONFLICT");

    let order = buy_coins(&app, &alice, &pack).await;
    assert_eq!((&order["coins"], &order["days"]), (&json!(10), &json!(0)));
    assert!(app.mailer.sent()[0].body.contains("10 moedas"));
    assert_eq!(coins(&app, &alice).await, (10, 0));
    // not a subscription
    assert_eq!(days_left(&app, &alice).await, 0);
    assert_eq!(mine(&app, &alice).await["orders"], json!([]));
    data(give(&app, &admin, 3).await);
    assert_eq!(coins(&app, &alice).await, (10, 3));

    // the price the person saw
    assert_eq!(error_code(&unlock(&app, &alice, &c, 3).await), "CONFLICT");
    // several at the same time: charged once, the given ones first
    let (a, b, d) = tokio::join!(
        unlock(&app, &alice, &c, 4),
        unlock(&app, &alice, &c, 4),
        unlock(&app, &alice, &c, 4)
    );
    for r in [a, b, d] {
        let r = data(r)["unlockChapter"].clone();
        assert_eq!(r["balance"]["total"], 9);
        assert_eq!(r["chapter"]["locked"], false);
        assert_eq!(r["chapter"]["pages"].as_array().unwrap().len(), 1);
    }
    assert_eq!(coins(&app, &alice).await, (9, 0));
    assert_eq!(see(&app, Some(&alice), &c).await["locked"], false);
    let bruno = app.register("bruno").await;
    assert_eq!(see(&app, Some(&bruno), &c).await["locked"], true);

    // different chapters at the same time never spend more than there is
    let mut chapters = Vec::new();
    for n in 12..16 {
        chapters.push(new_chapter(&app, &admin, n as f64).await);
    }
    let all = futures_join(&app, &alice, &chapters).await;
    assert_eq!(all, 2);
    assert_eq!(coins(&app, &alice).await, (1, 0));

    // in a list too, each with its own answer
    let q =
        "query($id: ID!) { work(id: $id) { chapters(first: 100) { nodes { id locked coins } } } }";
    let d = call(&app, &alice, q, json!({ "id": WORK })).await;
    let locked = d["work"]["chapters"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["locked"] == true)
        .count();
    assert_eq!(locked, 2);

    // the statement, without who of the team did it
    let q = "{ myCoinEntries { totalCount nodes { kind coins displayNumber item note madeBy } } }";
    let d = call(&app, &alice, q, json!({})).await["myCoinEntries"].clone();
    assert_eq!(d["totalCount"], 5);
    assert_eq!(d["nodes"][4]["item"], "10 moedas");
    assert_eq!(
        d["nodes"][3],
        json!({ "kind": "COURTESY", "coins": 3, "displayNumber": null, "item": null, "note": "teste", "madeBy": null })
    );
    assert_eq!(d["nodes"][2]["displayNumber"], "11");
    let q = "{ readerCoins(username: \"alice\") { balance { total } entries { nodes { madeBy } } } mostOpenedChapters { displayNumber times coins } billingTotals { coins coinsUsed sales } }";
    let d = call(&app, &admin, q, json!({})).await;
    assert_eq!(d["readerCoins"]["entries"]["nodes"][3]["madeBy"], "chefe");
    assert_eq!(d["mostOpenedChapters"].as_array().unwrap().len(), 3);
    assert_eq!(
        d["billingTotals"],
        json!({ "coins": 1, "coinsUsed": 12, "sales": 1 })
    );

    // removed while still paid: the coins come back, to where they came from
    let q = "mutation($id: ID!) { deleteChapter(id: $id) { id } }";
    call(&app, &admin, q, json!({ "id": c })).await;
    assert_eq!(coins(&app, &alice).await, (2, 3));
    let q = "mutation($id: ID!) { restoreChapter(id: $id) { id } }";
    call(&app, &admin, q, json!({ "id": c })).await;
    assert_eq!(see(&app, Some(&alice), &c).await["locked"], true);

    // the team takes only what there is
    assert_eq!(error_code(&give(&app, &admin, -6).await), "CONFLICT");
    data(give(&app, &admin, -4).await);
    assert_eq!(coins(&app, &alice).await, (1, 0));

    // subscribers read it without coins
    let order = buy(&app, &bruno, &plan, false).await;
    pay(&app, &order);
    check(&app, &bruno, &order).await;
    assert_eq!(see(&app, Some(&bruno), &c).await["locked"], false);
    assert_eq!(error_code(&unlock(&app, &bruno, &c, 4).await), "CONFLICT");

    // free for everyone: nothing to sell
    let q = "mutation($id: ID!) { freeChapter(id: $id) }";
    call(&app, &admin, q, json!({ "id": c })).await;
    let v = see(&app, None, &c).await;
    assert_eq!((&v["locked"], &v["coins"]), (&json!(false), &json!(null)));
    assert_eq!(error_code(&unlock(&app, &alice, &c, 4).await), "CONFLICT");

    // everything of the person goes with the account
    sql(&app, "DELETE FROM users WHERE username = 'alice'").await;
}

/// Opens them all at once; how many worked.
async fn futures_join(app: &TestApp, s: &Session, chapters: &[String]) -> usize {
    let [a, b, c, d] = chapters else {
        panic!("four")
    };
    let r = tokio::join!(
        unlock(app, s, a, 4),
        unlock(app, s, b, 4),
        unlock(app, s, c, 4),
        unlock(app, s, d, 4)
    );
    [r.0, r.1, r.2, r.3]
        .iter()
        .filter(|r| r["data"]["unlockChapter"].is_object())
        .count()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn giving_coins_back(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let (admin, _) = shop(&app).await;
    let pack = package(&app, &admin, 10, 500).await;
    sell(&app, &admin, json!(7), json!(4)).await;
    let c = new_chapter(&app, &admin, 11.0).await;
    let alice = app.register("alice").await;
    let can = async |app: &TestApp, i: usize| {
        let d = call(
            app,
            &alice,
            "{ myCoins { orders { id canRegret status } } }",
            json!({}),
        )
        .await;
        d["myCoins"]["orders"][i]["canRegret"] == true
    };
    let regret = "mutation($id: ID!) { regretOrder(id: $id) { status } }";

    // all there: everything goes back, once
    let first = buy_coins(&app, &alice, &pack).await;
    assert!(can(&app, 0).await);
    let v = json!({ "id": first["id"] });
    let (a, b) = tokio::join!(
        app.as_user(&alice, regret, v.clone()),
        app.as_user(&alice, regret, v.clone())
    );
    data(a);
    data(b);
    assert_eq!(coins(&app, &alice).await, (0, 0));
    assert_eq!(app.payments.refunds().len(), 1);

    // one coin short: not by themselves, but the team can
    let second = buy_coins(&app, &alice, &pack).await;
    data(unlock(&app, &alice, &c, 4).await);
    assert!(!can(&app, 0).await);
    let v = json!({ "id": second["id"] });
    let r = app.as_user(&alice, regret, v.clone()).await;
    assert_eq!(error_code(&r), "CONFLICT");
    // nor the latest purchase, when what is left is less than it
    let third = buy_coins(&app, &alice, &pack).await;
    let other = new_chapter(&app, &admin, 12.0).await;
    data(give(&app, &admin, -4).await);
    data(unlock(&app, &alice, &other, 4).await);
    // 8 left of 20
    assert_eq!(coins(&app, &alice).await, (8, 0));
    let r = app
        .as_user(&alice, regret, json!({ "id": third["id"] }))
        .await;
    assert_eq!(error_code(&r), "CONFLICT");
    let q = "mutation($id: ID!) { refundOrder(id: $id, reason: \"pedido\") { status } }";
    call(&app, &admin, q, v).await;
    assert_eq!(coins(&app, &alice).await, (-2, 0));

    // in debt: nothing opens until it is covered; what was opened stays
    let last = new_chapter(&app, &admin, 13.0).await;
    data(give(&app, &admin, 5).await);
    assert_eq!(
        error_code(&unlock(&app, &alice, &last, 4).await),
        "CONFLICT"
    );
    assert_eq!(see(&app, Some(&alice), &c).await["locked"], false);
    data(give(&app, &admin, 1).await);
    data(unlock(&app, &alice, &last, 4).await);
    assert_eq!(coins(&app, &alice).await, (-2, 2));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn published_chapters_become_paid(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let (admin, _) = shop(&app).await;
    let old = new_chapter(&app, &admin, 10.0).await;
    let hold = "mutation($w: ID!, $c: [ID!]!) { holdChapters(workId: $w, chapterIds: $c) }";
    let v = json!({ "w": WORK, "c": [old] });
    let r = app.as_user(&admin, hold, v.clone()).await;
    assert_eq!(error_code(&r), "CONFLICT");
    sell(&app, &admin, json!(null), json!(null)).await;

    let (alice, bruno) = (app.register("alice").await, app.register("bruno").await);
    sqlx::query(
        "INSERT INTO reading_history (user_id, work_id, chapter_id, page_number) VALUES ($1::uuid, $2::uuid, $3::uuid, 1)",
    )
    .bind(&alice.user_id)
    .bind(WORK)
    .bind(&old)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(call(&app, &admin, hold, v.clone()).await["holdChapters"], 1);
    assert_eq!(call(&app, &admin, hold, v).await["holdChapters"], 0);
    // who had started it goes on; without a price only subscribers read it
    assert_eq!(see(&app, Some(&alice), &old).await["locked"], false);
    let seen = see(&app, Some(&bruno), &old).await;
    assert_eq!(
        (&seen["locked"], &seen["coins"]),
        (&json!(true), &json!(null))
    );
    assert_eq!(error_code(&unlock(&app, &bruno, &old, 1).await), "CONFLICT");
    // off: free again
    data(early(&app, &admin, json!(null), false).await);
    assert_eq!(see(&app, None, &old).await["locked"], false);
}
