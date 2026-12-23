//! Ads sold by the site itself.

use infrastructure::images::encode_png;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::common::{data, error_code, test_config_with, Session, TestApp};

const SAVE: &str = "mutation($id: ID, $i: AdInput!) { saveAd(id: $id, input: $i) { id positions isPaused genreIds image { url width } mobileImage { width } } }";
const LIST: &str = "{ adsEnabled ads { id advertiser isPaused } }";

fn png(w: u32, h: u32) -> Vec<u8> {
    encode_png(w, h, |_, _| [20, 90, 160])
}

fn input() -> Value {
    json!({
        "advertiser": "Livraria Sol", "category": "BOOKS", "confirmsAllowed": true,
        "altText": "Quadrinhos com desconto", "linkUrl": "https://example.com/sol",
        "positions": ["WORK", "HOME", "HOME"], "weight": 3, "image": null, "mobileImage": null,
    })
}

async fn save(
    app: &TestApp,
    s: &Session,
    id: Option<&str>,
    input: Value,
    files: &[(&str, Vec<u8>)],
) -> Value {
    let files = files
        .iter()
        .map(|(f, b)| (format!("variables.i.{f}"), "a.png".into(), b.clone()))
        .collect();
    app.upload(
        Some(&s.access),
        SAVE,
        json!({ "id": id, "i": input }),
        files,
    )
    .await
    .1
}

fn field(r: &Value) -> &str {
    r["errors"][0]["extensions"]["fields"][0]["field"]
        .as_str()
        .unwrap_or_else(|| panic!("no field: {r}"))
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn an_ad_is_created_changed_paused_and_deleted(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let admin = app.user_with_role("chefe", "admin").await;

    let r = data(
        save(
            &app,
            &admin,
            None,
            input(),
            &[("image", png(970, 250)), ("mobileImage", png(320, 100))],
        )
        .await,
    );
    let ad = &r["saveAd"];
    let id = ad["id"].as_str().unwrap().to_owned();
    assert_eq!(ad["positions"], json!(["HOME", "WORK"]));
    assert_eq!(ad["image"]["width"], 970);
    assert_eq!(ad["mobileImage"]["width"], 320);

    // without new files the images stay; a new one takes the place of the old
    let r = data(save(&app, &admin, Some(&id), input(), &[]).await);
    assert_eq!(r["saveAd"]["mobileImage"]["width"], 320);
    let gone = "SELECT count(*) FROM media WHERE deleted_at IS NOT NULL";
    assert_eq!(count(&pool, gone).await, 0);
    let mut i = input();
    i["removeMobileImage"] = json!(true);
    let r = data(save(&app, &admin, Some(&id), i, &[("image", png(728, 90))]).await);
    assert_eq!(r["saveAd"]["image"]["width"], 728);
    assert_eq!(r["saveAd"]["mobileImage"], Value::Null);
    assert_eq!(count(&pool, gone).await, 2);

    // paused stays paused when changed
    let pause =
        "mutation($id: ID!, $p: Boolean!) { setAdPaused(id: $id, paused: $p) { isPaused } }";
    for _ in 0..2 {
        let r = app
            .as_user(&admin, pause, json!({ "id": id, "p": true }))
            .await;
        assert_eq!(data(r)["setAdPaused"]["isPaused"], true);
    }
    let r = data(save(&app, &admin, Some(&id), input(), &[]).await);
    assert_eq!(r["saveAd"]["isPaused"], true);

    let r = data(app.as_user(&admin, LIST, json!({})).await);
    assert_eq!(r["adsEnabled"], false, "they start off");
    let on = "mutation { setAdsEnabled(enabled: true) }";
    data(app.as_user(&admin, on, json!({})).await);
    data(app.as_user(&admin, on, json!({})).await);
    let r = data(app.as_user(&admin, LIST, json!({})).await);
    assert_eq!(r["adsEnabled"], true);
    assert_eq!(r["ads"][0]["advertiser"], "Livraria Sol");

    let del = "mutation($id: ID!) { deleteAd(id: $id) }";
    data(app.as_user(&admin, del, json!({ "id": id })).await);
    assert_eq!(
        error_code(&app.as_user(&admin, del, json!({ "id": id })).await),
        "NOT_FOUND"
    );
    assert_eq!(count(&pool, gone).await, 3);
    let logged: Vec<String> =
        sqlx::query_scalar("SELECT action FROM audit_logs WHERE entity_type = 'ad' ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    let mut logged = logged;
    logged.sort();
    assert_eq!(
        logged,
        [
            "ad.created",
            "ad.deleted",
            "ad.paused",
            "ad.updated",
            "ad.updated",
            "ad.updated",
            "ads.enabled"
        ]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn what_is_wrong_is_refused_and_leaves_nothing_behind(pool: PgPool) {
    // the limit of the ads is what must stop it, not the one of every upload
    let config = test_config_with(&[("MEDIA_MAX_FILE_BYTES", "1000000")]);
    let app = TestApp::with_config(pool.clone(), config).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let before = count(&pool, "SELECT count(*) FROM media").await;
    let good = [("image", png(728, 90))];

    for (key, value, wrong) in [
        ("confirmsAllowed", json!(false), "confirmsAllowed"),
        ("advertiser", json!("  "), "advertiser"),
        ("altText", json!(""), "altText"),
        ("linkUrl", json!("javascript:alert(1)"), "linkUrl"),
        ("positions", json!([]), "positions"),
        ("weight", json!(11), "weight"),
        ("endsAt", json!("2020-01-01T00:00:00Z"), "endsAt"),
        (
            "genreIds",
            json!(["0193f000-0000-7000-8000-00000000ffff"]),
            "genreIds",
        ),
    ] {
        let mut i = input();
        i[key] = value;
        assert_eq!(field(&save(&app, &admin, None, i, &good).await), wrong);
    }
    assert_eq!(
        field(&save(&app, &admin, None, input(), &[]).await),
        "image"
    );
    let gif = b"GIF89a\x20\x03\x64\x00\x00\x00\x00;".to_vec();
    let mut heavy = png(728, 90);
    heavy.resize(501 * 1024, 0);
    for bad in [png(300, 100), png(700, 700), gif, heavy, b"<svg/>".to_vec()] {
        assert_eq!(
            field(&save(&app, &admin, None, input(), &[("image", bad)]).await),
            "image"
        );
    }
    let r = save(
        &app,
        &admin,
        None,
        input(),
        &[good[0].clone(), ("mobileImage", png(300, 600))],
    )
    .await;
    assert_eq!(field(&r), "mobileImage");
    assert_eq!(count(&pool, "SELECT count(*) FROM media").await, before);
    assert_eq!(count(&pool, "SELECT count(*) FROM ads").await, 0);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn only_who_manages_ads_sees_or_changes_them(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("edita", "editor").await;
    let id = "0193f000-0000-7000-8000-00000000ffff";
    for q in [
        "{ ads { id } }".to_string(),
        "{ adsEnabled }".into(),
        format!("mutation {{ setAdPaused(id: \"{id}\", paused: true) {{ id }} }}"),
        "mutation { setAdsEnabled(enabled: false) }".into(),
        format!("mutation {{ deleteAd(id: \"{id}\") }}"),
    ] {
        assert_eq!(
            error_code(&app.as_user(&editor, &q, json!({})).await),
            "FORBIDDEN",
            "{q}"
        );
        assert_eq!(
            error_code(&app.gql(&q, json!({})).await),
            "UNAUTHENTICATED",
            "{q}"
        );
    }
    let r = save(&app, &editor, None, input(), &[("image", png(728, 90))]).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
}
