//! The person's data: a copy of it, and the end of the account.

use crate::common::{data, error_code, TestApp};
use serde_json::json;
use sqlx::PgPool;

const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const DELETE: &str = "mutation($p: String!) { deleteAccount(password: $p) }";

#[sqlx::test(migrations = "../../migrations")]
async fn copy_of_the_data(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let ana = app.register("ana").await;
    let bia = app.register("bia").await;
    for (s, text) in [(&ana, "texto da ana"), (&bia, "texto da bia")] {
        sqlx::query(
            "INSERT INTO comments (id, work_id, chapter_id, user_id, body) \
             SELECT gen_random_uuid(), work_id, id, $1::uuid, $2 FROM chapters WHERE work_id = $3::uuid LIMIT 1",
        )
        .bind(&s.user_id)
        .bind(text)
        .bind(WORK)
        .execute(&pool)
        .await
        .unwrap();
    }
    let copy = data(app.as_user(&ana, "{ myData }", json!({})).await)["myData"].clone();
    assert_eq!(copy["conta"]["usuario"], "ana");
    assert_eq!(copy["comentarios"][0]["texto"], "texto da ana");
    assert_eq!(copy["compras"], json!([]));
    assert_eq!(copy["sessoes"].as_array().unwrap().len(), 1);
    let text = copy.to_string();
    for secret in ["bia", "argon2", "hash"] {
        assert!(!text.contains(secret), "{secret} in the copy");
    }
    assert_eq!(
        error_code(&app.gql("{ myData }", json!({})).await),
        "UNAUTHENTICATED"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn leaving(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let ana = app.register("ana").await;
    let chief = app.user_with_role("chefe", "admin").await;
    let password = crate::common::PASSWORD;
    sqlx::query(
        "INSERT INTO comments (id, work_id, chapter_id, user_id, body) \
         SELECT gen_random_uuid(), work_id, id, $1::uuid, 'some' FROM chapters WHERE work_id = $2::uuid LIMIT 1",
    )
    .bind(&ana.user_id)
    .bind(WORK)
    .execute(&pool)
    .await
    .unwrap();
    // a purchase that was paid, and one that will be
    let settings = json!({ "i": { "salesEnabled": true, "sellerName": "Fulano", "sellerDocument": "529.982.247-25",
        "sellerAddress": "Rua A, 1", "sellerEmail": "vendas@example.com" } });
    let mut open = uuid::Uuid::nil();
    for name in ["30 dias", "60 dias"] {
        let q = "mutation($i: PlanInput!) { savePlan(input: $i) { id } }";
        let i = json!({ "name": name, "days": 30, "priceCents": 990, "isActive": true });
        let plan = data(app.as_user(&chief, q, json!({ "i": i })).await)["savePlan"]["id"].clone();
        let q = "mutation($i: BillingSettingsInput!) { saveBillingSettings(input: $i) { salesEnabled } }";
        data(app.as_user(&chief, q, settings.clone()).await);
        let q = "mutation($p: ID!) { buy(planId: $p, renew: false, acceptsTerms: true) { id } }";
        let order = data(app.as_user(&ana, q, json!({ "p": plan })).await)["buy"]["id"].clone();
        open = order.as_str().unwrap().parse().unwrap();
        if name == "30 dias" {
            app.payments.pay(open, None).unwrap();
            let q = "mutation($id: ID!) { checkOrder(id: $id) { status } }";
            let paid = data(app.as_user(&ana, q, json!({ "id": order })).await);
            assert_eq!(paid["checkOrder"]["status"], "PAID");
        }
    }

    let wrong = app
        .as_user(&ana, DELETE, json!({ "p": "outra senha" }))
        .await;
    assert_eq!(error_code(&wrong), "BAD_USER_INPUT");
    // the panel does not lose people this way
    let team = app.as_user(&chief, DELETE, json!({ "p": password })).await;
    assert_eq!(error_code(&team), "CONFLICT");

    // at once: one of them does it, nothing breaks
    let vars = json!({ "p": password });
    let (a, b) = tokio::join!(
        app.as_user(&ana, DELETE, vars.clone()),
        app.as_user(&ana, DELETE, vars)
    );
    assert!([a, b].iter().any(|r| r["data"]["deleteAccount"] == true));

    let me = app.as_user(&ana, "{ me { id } }", json!({})).await;
    assert!(me["data"]["me"].is_null());
    let (users, texts, orders): (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM users WHERE username = 'ana'), \
           (SELECT count(*) FROM comments WHERE body = 'some'), \
           (SELECT count(*) FROM orders WHERE user_id IS NULL)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((users, texts, orders), (0, 0, 2));
    // the name and the address are free again
    app.register("ana").await;

    // money that arrives later goes back
    app.payments.pay(open, None).unwrap();
    sqlx::query("UPDATE orders SET next_check_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    app.app.billing_upkeep().await.unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM orders WHERE id = $1")
        .bind(open)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "refunded");
}

#[sqlx::test(migrations = "../../migrations")]
async fn old_access_records(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let ana = app.register("ana").await;
    sqlx::raw_sql(
        "INSERT INTO security_events (kind, ip, created_at) VALUES ('login_failed', '1.1.1.1', now() - interval '184 days')",
    )
    .execute(&pool)
    .await
    .unwrap();
    app.app.forget_old_access().await.unwrap();
    let old: i64 = sqlx::query_scalar("SELECT count(*) FROM security_events WHERE ip = '1.1.1.1'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(old, 0);
    // recent ones and live sessions stay
    let me = app.as_user(&ana, "{ me { id } }", json!({})).await;
    assert!(me["data"]["me"]["id"].is_string());
}
