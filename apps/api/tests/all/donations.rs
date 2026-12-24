//! The parts of the site about money: turning them on and off, and donations.

use axum::{
    body::Body,
    http::{header, Request},
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::common::{data, error_code, TestApp};

const PARTS: &str = "{ siteParts { sales donations canCharge canDonate donationsTest } }";
const START: &str = "mutation($c: Int!) { startDonation(amountCents: $c) { reference url } }";
const PAID: &str = "query($r: String!) { donationPaid(reference: $r) }";

async fn turn(app: &TestApp, admin: &str, sales: bool, donations: bool) {
    let q = "mutation($i: BillingSettingsInput!) { saveBillingSettings(input: $i) { salesEnabled donationsEnabled } }";
    let i = json!({ "i": { "salesEnabled": sales, "donationsEnabled": donations, "sellerName": "",
        "sellerDocument": "", "sellerAddress": "", "sellerEmail": "" } });
    let d = data(app.gql_with(q, i, Some(admin)).await);
    assert_eq!(
        d["saveBillingSettings"],
        json!({ "salesEnabled": sales, "donationsEnabled": donations })
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn giving_without_an_account(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let r = app.gql(START, json!({ "c": 1000 })).await;
    assert_eq!(error_code(&r), "NOT_FOUND");
    let admin = app.user_with_role("chefe", "admin").await;
    turn(&app, &admin.access, false, true).await;
    let d = data(app.gql(PARTS, json!({})).await);
    assert_eq!(
        d["siteParts"],
        json!({ "sales": false, "donations": true, "canCharge": true, "canDonate": true, "donationsTest": true })
    );
    for cents in [0, 99, 100_001, -500] {
        let r = app.gql(START, json!({ "c": cents })).await;
        assert_eq!(error_code(&r), "BAD_USER_INPUT", "{cents}");
    }

    let d = data(app.gql(START, json!({ "c": 1000 })).await);
    let reference = d["startDonation"]["reference"].clone();
    let url = d["startDonation"]["url"].as_str().unwrap().to_owned();
    let paid = |r: Value| {
        let app = &app;
        async move { data(app.gql(PAID, json!({ "r": r })).await)["donationPaid"].clone() }
    };
    assert_eq!(paid(reference.clone()).await, false);
    assert_eq!(paid(json!("outra")).await, false);

    // the page opens in a frame of the reader, and of nobody else
    app.donations.pay(reference.as_str().unwrap());
    assert_eq!(paid(reference.clone()).await, true);
    for path in [
        "/donations/done",
        url.strip_prefix("http://localhost:8787").unwrap(),
    ] {
        let req = Request::get(path).body(Body::empty()).unwrap();
        let res = app.router.clone().oneshot(req).await.unwrap();
        // the pretended page only exists when the configuration asks for it
        if path == "/donations/done" {
            assert_eq!(res.status(), 200);
            let csp = res.headers()[header::CONTENT_SECURITY_POLICY]
                .to_str()
                .unwrap();
            assert!(
                csp.ends_with("frame-ancestors http://localhost:3000"),
                "{csp}"
            );
        } else {
            assert_eq!(res.status(), 404);
        }
    }

    // turned off: no new ones, and the one on its way is still answered
    turn(&app, &admin.access, false, false).await;
    let r = app.gql(START, json!({ "c": 1000 })).await;
    assert_eq!(error_code(&r), "NOT_FOUND");
    assert_eq!(paid(reference).await, true);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn donations_have_a_limit(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    turn(&app, &admin.access, false, true).await;
    for _ in 0..20 {
        data(app.gql(START, json!({ "c": 500 })).await);
    }
    let r = app.gql(START, json!({ "c": 500 })).await;
    assert_eq!(error_code(&r), "RATE_LIMITED");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn without_sales_every_chapter_is_free(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let (id, held): (uuid::Uuid, bool) = sqlx::query_as(
        "UPDATE chapters SET held = true WHERE id = (SELECT id FROM chapters WHERE publication_status = 'published' \
         ORDER BY id LIMIT 1) RETURNING id, held",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(held);
    let dated: uuid::Uuid = sqlx::query_scalar(
        "UPDATE chapters SET free_at = now() + interval '3 days' WHERE id = (SELECT id FROM chapters \
         WHERE publication_status = 'published' AND NOT held ORDER BY id LIMIT 1) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let q = "query($id: ID!) { chapter(id: $id) { paid locked freeAt coins } }";
    for (sales, id) in [
        (true, id),
        (false, id),
        (true, id),
        (false, dated),
        (true, dated),
    ] {
        turn(&app, &admin.access, sales, false).await;
        let d = data(app.gql(q, json!({ "id": id })).await);
        assert_eq!(d["chapter"]["paid"], sales);
        assert_eq!(d["chapter"]["locked"], sales);
        assert_eq!(d["chapter"]["freeAt"].is_null(), !(sales && id == dated));
    }
}
