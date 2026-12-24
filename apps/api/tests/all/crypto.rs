//! Orders paid in coins of a network anyone can read and write to.

use crate::common::{data, error_code, Session, TestApp};
use chrono::{DateTime, Duration, Utc};
use domain::crypto::CryptoCoin::{self, Usdc, Usdt};
use serde_json::{json, Value};
use sqlx::PgPool;

struct Shop {
    app: TestApp,
    admin: Session,
    package: String,
}

struct Bill {
    order: String,
    amount: i64,
    code: String,
}

async fn shop(pool: PgPool) -> Shop {
    let app = TestApp::with_chain(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let q = "mutation($i: CoinPackageInput!) { saveCoinPackage(input: $i) { id } }";
    let i = json!({ "name": "100 moedas", "coins": 100, "priceCents": 1000, "isActive": true });
    let d = data(app.as_user(&admin, q, json!({ "i": i })).await);
    let package = d["saveCoinPackage"]["id"].as_str().unwrap().to_string();
    let q =
        "mutation($i: BillingSettingsInput!) { saveBillingSettings(input: $i) { salesEnabled } }";
    let i = json!({ "salesEnabled": true, "sellerName": "Fulano", "sellerDocument": "529.982.247-25",
        "sellerAddress": "Rua A, 1", "sellerEmail": "vendas@example.com" });
    data(app.as_user(&admin, q, json!({ "i": i })).await);
    Shop {
        app,
        admin,
        package,
    }
}

const QUOTE: &str = "mutation($id: ID!, $c: CryptoCoin!) { quoteOrder(id: $id, coin: $c) \
    { coin amount received address payUrl rate expiresAt } }";

impl Shop {
    async fn order(&self, s: &Session) -> Value {
        let q = "mutation($p: ID!) { buyCoins(packageId: $p, acceptsTerms: true) { id checkoutUrl status } }";
        let d = data(self.app.as_user(s, q, json!({ "p": self.package })).await);
        d["buyCoins"].clone()
    }

    async fn bill(&self, s: &Session) -> Bill {
        let order = self.order(s).await["id"].as_str().unwrap().to_string();
        let v = json!({ "id": order, "c": "USDC" });
        let q = data(self.app.as_user(s, QUOTE, v).await)["quoteOrder"].clone();
        let url = q["payUrl"].as_str().unwrap();
        let code = url.split("reference=").nth(1).unwrap();
        let amount: f64 = q["amount"].as_str().unwrap().parse().unwrap();
        Bill {
            order,
            amount: (amount * 1e6).round() as i64,
            code: code.split('&').next().unwrap().into(),
        }
    }

    fn send(&self, coin: CryptoCoin, amount: i64, code: Option<&str>) -> String {
        self.app.chain.chain.send(coin, amount, code, Utc::now())
    }

    fn send_at(&self, amount: i64, code: Option<&str>, at: DateTime<Utc>) {
        self.app.chain.chain.send(Usdc, amount, code, at);
    }

    async fn check(&self, s: &Session, b: &Bill) -> String {
        let q = "mutation($id: ID!) { checkOrder(id: $id) { status } }";
        let d = data(self.app.as_user(s, q, json!({ "id": b.order })).await);
        d["checkOrder"]["status"].as_str().unwrap().into()
    }

    async fn coins(&self, s: &Session) -> i64 {
        let d = self
            .app
            .as_user(s, "{ myCoins { balance { total } } }", json!({}));
        data(d.await)["myCoins"]["balance"]["total"]
            .as_i64()
            .unwrap()
    }

    /// Status and problem of everything that arrived, in order.
    async fn arrived(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT concat_ws(' ', status, problem) FROM crypto_transfers ORDER BY created_at, sent_at",
        )
        .fetch_all(&self.app.pool)
        .await
        .unwrap()
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn paying_with_the_code(pool: PgPool) {
    let shop = shop(pool).await;
    let ana = shop.app.register("ana").await;
    // needs an account, and offers what the wallet can receive
    let r = shop.app.gql("{ paymentCoins }", json!({})).await;
    assert_eq!(error_code(&r), "UNAUTHENTICATED");
    let d = data(shop.app.as_user(&ana, "{ paymentCoins }", json!({})).await);
    assert_eq!(d["paymentCoins"], json!(["USDC", "USDT"]));

    let order = shop.order(&ana).await;
    let page = format!(
        "http://localhost:3000/pagar?pedido={}",
        order["id"].as_str().unwrap()
    );
    assert_eq!(order["checkoutUrl"], page);
    let v = json!({ "id": order["id"], "c": "USDC" });
    let q = data(shop.app.as_user(&ana, QUOTE, v.clone()).await)["quoteOrder"].clone();
    // R$ 10 at 5 reais, and a little to tell it from the others
    let bill = shop.bill(&ana).await;
    assert!((2_000_000..=2_005_000).contains(&bill.amount));
    assert_eq!(
        (&q["received"], &q["rate"]),
        (&json!("0"), &json!(5_000_000))
    );
    let url = q["payUrl"].as_str().unwrap();
    let start = format!(
        "solana:PretendShop?amount={}&spl-token=usdc&reference=",
        q["amount"].as_str().unwrap()
    );
    assert!(url.starts_with(&start), "{url}");
    // the same while it is good
    let again = data(shop.app.as_user(&ana, QUOTE, v.clone()).await);
    assert_eq!(again["quoteOrder"], q);
    // of nobody else
    let bia = shop.app.register("bia").await;
    let r = shop.app.as_user(&bia, QUOTE, v).await;
    assert_eq!(error_code(&r), "NOT_FOUND");

    assert_eq!(shop.check(&ana, &bill).await, "OPEN");
    shop.send(Usdc, bill.amount, Some(&bill.code));
    let done = tokio::join!(shop.check(&ana, &bill), shop.app.app.billing_upkeep());
    assert_eq!(done.0, "PAID");
    done.1.unwrap();
    assert_eq!(shop.check(&ana, &bill).await, "PAID");
    assert_eq!(shop.coins(&ana).await, 100);
    assert_eq!(shop.arrived().await, ["counted"]);
    // nothing more to pay
    let v = json!({ "id": bill.order, "c": "USDC" });
    let r = shop.app.as_user(&ana, QUOTE, v).await;
    assert_eq!(error_code(&r), "CONFLICT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn nobody_takes_the_payment_of_another(pool: PgPool) {
    let shop = shop(pool).await;
    let (ana, thief) = (
        shop.app.register("ana").await,
        shop.app.register("ladra").await,
    );
    let (hers, his) = (shop.bill(&ana).await, shop.bill(&thief).await);
    assert_ne!(hers.amount, his.amount);
    assert_ne!(hers.code, his.code);

    // an open order gets nothing out of the payment of someone else
    shop.send(Usdc, hers.amount, Some(&hers.code));
    assert_eq!(shop.check(&thief, &his).await, "OPEN");
    assert_eq!(shop.check(&ana, &hers).await, "PAID");
    assert_eq!((shop.coins(&ana).await, shop.coins(&thief).await), (100, 0));

    // almost nothing with a code, the wrong coin, or money that never came
    shop.send(Usdc, 1, Some(&his.code));
    shop.send(Usdc, 20_000, Some(&his.code));
    shop.send(Usdt, his.amount, Some(&his.code));
    shop.send(Usdc, 0, Some(&his.code));
    assert_eq!(shop.check(&thief, &his).await, "OPEN");
    assert_eq!(shop.coins(&thief).await, 0);
    assert_eq!(
        shop.arrived().await,
        ["counted", "review short", "review other_coin"]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn one_payment_pays_one_order(pool: PgPool) {
    let shop = shop(pool).await;
    let (a, b) = (
        shop.app.register("ana").await,
        shop.app.register("bia").await,
    );
    let (one, two) = (shop.bill(&a).await, shop.bill(&b).await);
    let t = infrastructure::chain::Incoming {
        signature: "both".into(),
        at: Utc::now(),
        amount: Some(one.amount.max(two.amount)),
        sender: "x".into(),
        keys: vec![one.code.clone(), two.code.clone()],
    };
    shop.app.chain.chain.add(Usdc, t);
    let paid = [shop.check(&a, &one).await, shop.check(&b, &two).await];
    let paid = paid.iter().filter(|s| *s == "PAID").count();
    assert_eq!(paid, 1);
    assert_eq!(shop.coins(&a).await + shop.coins(&b).await, 100);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn amounts_that_are_not_the_one(pool: PgPool) {
    let shop = shop(pool).await;
    let users = [
        shop.app.register("ana").await,
        shop.app.register("bia").await,
        shop.app.register("cida").await,
        shop.app.register("duda").await,
    ];
    let mut bills = Vec::new();
    for u in &users {
        bills.push(shop.bill(u).await);
    }
    // half a percent less is fine
    shop.send(Usdc, bills[0].amount * 995 / 1000, Some(&bills[0].code));
    assert_eq!(shop.check(&users[0], &bills[0]).await, "PAID");

    // in two parts: the page asks for what is missing
    let first = bills[1].amount / 2;
    shop.send(Usdc, first, Some(&bills[1].code));
    assert_eq!(shop.check(&users[1], &bills[1]).await, "OPEN");
    let v = json!({ "id": bills[1].order, "c": "USDC" });
    let q = data(shop.app.as_user(&users[1], QUOTE, v).await)["quoteOrder"].clone();
    let missing = domain::crypto::coin_text(bills[1].amount - first);
    assert_eq!(q["received"], domain::crypto::coin_text(first));
    assert!(q["payUrl"]
        .as_str()
        .unwrap()
        .contains(&format!("amount={missing}&")));
    shop.send(Usdc, bills[1].amount - first, Some(&bills[1].code));
    assert_eq!(shop.check(&users[1], &bills[1]).await, "PAID");

    // twice as much pays, and the team hears about the rest
    shop.send(Usdc, bills[2].amount * 2, Some(&bills[2].code));
    assert_eq!(shop.check(&users[2], &bills[2]).await, "PAID");

    // typed by hand, without the code: the exact amount tells whose it is
    shop.send(Usdc, bills[3].amount + 1, None);
    assert_eq!(shop.check(&users[3], &bills[3]).await, "OPEN");
    shop.send(Usdc, bills[3].amount, None);
    assert_eq!(shop.check(&users[3], &bills[3]).await, "PAID");
    // and paid again
    shop.send(Usdc, bills[3].amount, Some(&bills[3].code));
    shop.app.app.billing_upkeep().await.unwrap();

    for u in &users {
        assert_eq!(shop.coins(u).await, 100);
    }
    assert_eq!(
        shop.arrived().await,
        [
            "counted",
            "counted",
            "counted",
            "review over",
            "review no_order",
            "counted",
            "review already_paid"
        ]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn time_and_failures(pool: PgPool) {
    let shop = shop(pool).await;
    let (ana, bia) = (
        shop.app.register("ana").await,
        shop.app.register("bia").await,
    );
    let (one, two) = (shop.bill(&ana).await, shop.bill(&bia).await);
    // from before the shop looked: not a purchase
    shop.send_at(5_000_000, None, Utc::now() - Duration::days(1));
    // after the price expired
    shop.send_at(
        one.amount,
        Some(&one.code),
        Utc::now() + Duration::minutes(40),
    );
    assert_eq!(shop.check(&ana, &one).await, "OPEN");
    assert_eq!(shop.arrived().await, ["review late"]);

    // in time, with the network away until the order was over: it still counts
    let net = &shop.app.chain.chain;
    net.fail(true);
    shop.send(Usdc, two.amount, Some(&two.code));
    let q = "mutation($id: ID!) { checkOrder(id: $id) { status } }";
    let r = shop.app.as_user(&bia, q, json!({ "id": two.order })).await;
    assert_eq!(error_code(&r), "CONFLICT");
    sqlx::query("UPDATE orders SET expires_at = now() - interval '2 hours', next_check_at = now()")
        .execute(&shop.app.pool)
        .await
        .unwrap();
    shop.app.app.billing_upkeep().await.unwrap();
    assert_eq!(status(&shop, &two).await, "open", "not before it is read");
    net.fail(false);
    sqlx::query("UPDATE orders SET next_check_at = now()")
        .execute(&shop.app.pool)
        .await
        .unwrap();
    shop.app.app.billing_upkeep().await.unwrap();
    assert_eq!(status(&shop, &two).await, "paid");
    assert_eq!(status(&shop, &one).await, "expired");
    assert_eq!(shop.coins(&bia).await, 100);

    // money goes back by hand: the coins leave, the order waits
    let q = "mutation($id: ID!) { regretOrder(id: $id) { status } }";
    let d = data(shop.app.as_user(&bia, q, json!({ "id": two.order })).await);
    assert_eq!(d["regretOrder"]["status"], "REFUNDING");
    shop.app.app.billing_upkeep().await.unwrap();
    assert_eq!(status(&shop, &two).await, "refunding");
    assert_eq!(shop.coins(&bia).await, 0);
    let _ = &shop.admin;
}

async fn status(shop: &Shop, b: &Bill) -> String {
    sqlx::query_scalar("SELECT status FROM orders WHERE id = $1::uuid")
        .bind(&b.order)
        .fetch_one(&shop.app.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn reading_goes_on_from_where_it_stopped(pool: PgPool) {
    let shop = shop(pool).await;
    let ana = shop.app.register("ana").await;
    let bill = shop.bill(&ana).await;
    sqlx::query("UPDATE crypto_scans SET started_at = now() - interval '1 day'")
        .execute(&shop.app.pool)
        .await
        .unwrap();
    shop.send_at(3_000_000, None, Utc::now() - Duration::hours(1));
    // one the servers can't show yet
    let hidden = |amount| infrastructure::chain::Incoming {
        signature: "later".into(),
        at: Utc::now() - Duration::minutes(30),
        amount,
        sender: String::new(),
        keys: vec![bill.code.clone()],
    };
    let net = &shop.app.chain.chain;
    net.add(Usdc, hidden(None));
    shop.send_at(4_000_000, None, Utc::now() - Duration::minutes(20));
    assert!(!shop.app.app.read_payments().await.unwrap());
    let cursor = || async {
        sqlx::query_scalar::<_, Option<String>>(
            "SELECT cursor FROM crypto_scans WHERE coin = 'usdc'",
        )
        .fetch_one(&shop.app.pool)
        .await
        .unwrap()
    };
    let before = cursor().await.unwrap();
    assert!(before.starts_with("pretend"));
    // the ones after it were read, and the next time finds it
    assert_eq!(shop.arrived().await.len(), 2);
    net.show("later", bill.amount);
    assert!(shop.app.app.read_payments().await.unwrap());
    assert_eq!(shop.arrived().await.len(), 3);
    assert_ne!(cursor().await.unwrap(), before);
}

#[test]
fn settings_of_the_wallet() {
    let with = |extra: &[(&'static str, &'static str)]| {
        let mut vars = vec![
            ("APP_ENV", "development"),
            ("DATABASE_URL", "postgres://unused@localhost/unused"),
            ("S3_ENDPOINT", "http://127.0.0.1:1"),
            ("S3_BUCKET", "b"),
            ("S3_ACCESS_KEY", "k"),
            ("S3_SECRET_KEY", "s"),
            ("PAYMENTS", "solana"),
        ];
        vars.extend_from_slice(extra);
        api::config::Config::from_source(&vars)
    };
    let wallet = (
        "SOLANA_WALLET",
        "1nc1nerator11111111111111111111111111111111",
    );
    assert!(with(&[wallet]).is_ok());
    assert!(with(&[wallet, ("SOLANA_NETWORK", "devnet")]).is_ok());
    for bad in [
        &[][..],
        // an Ethereum address, or a server without encryption
        &[(
            "SOLANA_WALLET",
            "0xa0Ee7A142d267C1f36714E4a8F75612F20a79720",
        )],
        &[wallet, ("SOLANA_SERVERS", "http://example.com")],
        &[wallet, ("SOLANA_NETWORK", "other")],
    ] {
        assert!(with(bad).is_err(), "{bad:?}");
    }
}
