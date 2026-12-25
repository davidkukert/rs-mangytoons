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
        "{ adNetwork { enabled } }".into(),
        "{ adsterra { site } }".into(),
        "mutation { saveAdsterra(input: { site: false, app: false, places: [] }) { site } }".into(),
        "mutation { saveAdNetwork(input: { enabled: false, places: [] }) { enabled } }".into(),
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

const AD: &str =
    "query($p: AdPosition!, $w: String) { adPlace(position: $p, workSlug: $w) { ad { id altText linkUrl image { url width height } mobileImage { width } } network { client slot } } }";
const COUNT: &str =
    "mutation($i: ID!, $p: AdPosition!, $e: AdEvent!) { countAd(id: $i, position: $p, event: $e) }";

async fn shown(app: &TestApp, who: Option<&Session>, position: &str, work: Option<&str>) -> Value {
    let r = app
        .gql_with(
            AD,
            json!({ "p": position, "w": work }),
            who.map(|s| s.access.as_str()),
        )
        .await;
    data(r)["adPlace"]["ad"]["altText"].clone()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn readers_get_ads_by_place_and_genre_and_subscribers_none(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let reader = app.register("leitora").await;
    let (slug, genre): (String, uuid::Uuid) = sqlx::query_as(
        "SELECT w.slug, g.genre_id FROM works w JOIN work_genres g ON g.work_id = w.id \
         WHERE w.publication_status = 'published' ORDER BY w.slug LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let other: String = sqlx::query_scalar(
        "SELECT slug FROM works w WHERE publication_status = 'published' AND NOT EXISTS \
         (SELECT 1 FROM work_genres g WHERE g.work_id = w.id AND g.genre_id = $1) LIMIT 1",
    )
    .bind(genre)
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut i = input();
    i["genreIds"] = json!([genre]);
    let r = data(save(&app, &admin, None, i, &[("image", png(728, 90))]).await);
    let id = r["saveAd"]["id"].as_str().unwrap().to_owned();

    assert_eq!(
        shown(&app, None, "HOME", None).await,
        Value::Null,
        "ads start off"
    );
    data(
        app.as_user(
            &admin,
            "mutation { setAdsEnabled(enabled: true) }",
            json!({}),
        )
        .await,
    );
    let ad = json!("Quadrinhos com desconto");
    assert_eq!(shown(&app, None, "HOME", None).await, ad);
    assert_eq!(shown(&app, Some(&reader), "WORK", Some(&slug)).await, ad);
    assert_eq!(shown(&app, None, "WORK", Some(&other)).await, Value::Null);
    assert_eq!(shown(&app, None, "WORK", None).await, Value::Null);
    assert_eq!(
        shown(&app, None, "CATALOG", None).await,
        Value::Null,
        "not one of its places"
    );

    // paused, over or not started yet
    for sql in [
        "UPDATE ads SET is_paused = true",
        "UPDATE ads SET is_paused = false, starts_at = now() - interval '2 days', ends_at = now() - interval '1 day'",
        "UPDATE ads SET starts_at = now() + interval '1 day', ends_at = NULL",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
        assert_eq!(shown(&app, None, "HOME", None).await, Value::Null, "{sql}");
    }
    sqlx::query("UPDATE ads SET starts_at = now() - interval '1 day'")
        .execute(&pool)
        .await
        .unwrap();

    // access given by the team counts as a subscription
    let give = "mutation { grantCourtesy(username: \"leitora\", days: 30, note: \"\") }";
    data(app.as_user(&admin, give, json!({})).await);
    assert_eq!(shown(&app, Some(&reader), "HOME", None).await, Value::Null);
    assert_eq!(shown(&app, None, "HOME", None).await, ad);

    // sums by day and place, without who
    for (p, e, n) in [
        ("HOME", "VIEW", 3),
        ("WORK", "VIEW", 1),
        ("HOME", "CLICK", 1),
        ("CATALOG", "VIEW", 1),
    ] {
        for _ in 0..n {
            data(app.gql(COUNT, json!({ "i": id, "p": p, "e": e })).await);
        }
    }
    let days =
        "query($i: ID!) { ads { views clicks } adDays(id: $i, days: 7) { position views clicks } }";
    let r = data(app.as_user(&admin, days, json!({ "i": id })).await);
    assert_eq!(r["ads"][0], json!({ "views": 4, "clicks": 1 }));
    assert_eq!(
        r["adDays"],
        json!([{ "position": "HOME", "views": 3, "clicks": 1 }, { "position": "WORK", "views": 1, "clicks": 0 }])
    );
    assert_eq!(
        error_code(&app.as_user(&reader, days, json!({ "i": id })).await),
        "FORBIDDEN"
    );
    // someone clicking without stopping doesn't count forever
    for _ in 0..40 {
        data(
            app.gql(COUNT, json!({ "i": id, "p": "HOME", "e": "CLICK" }))
                .await,
        );
    }
    let r = data(app.as_user(&admin, days, json!({ "i": id })).await);
    assert_eq!(r["ads"][0]["clicks"], 30);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_heavier_ad_comes_up_more_often(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    data(
        app.as_user(
            &admin,
            "mutation { setAdsEnabled(enabled: true) }",
            json!({}),
        )
        .await,
    );
    for (alt, weight) in [("leve", 1), ("pesado", 9)] {
        let mut i = input();
        i["altText"] = json!(alt);
        i["weight"] = json!(weight);
        data(save(&app, &admin, None, i, &[("image", png(728, 90))]).await);
    }
    let mut heavy = 0;
    for _ in 0..200 {
        heavy += i32::from(shown(&app, None, "HOME", None).await == "pesado");
    }
    // 180 expected; out of this range once in millions of runs
    assert!((155..200).contains(&heavy), "{heavy} of 200");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_network_goes_only_where_it_may(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let set = "mutation($i: AdNetworkInput!) { saveAdNetwork(input: $i) { enabled client places { position source slot } } }";
    let client = "ca-pub-1234567890123456";
    let place = |p: &str, s: &str, slot: Value| json!({ "position": p, "source": s, "slot": slot });
    let home = place("HOME", "NETWORK", json!("1234567890"));

    for (input, wrong) in [
        (json!({ "enabled": true, "places": [] }), "client"),
        (
            json!({ "enabled": false, "client": "ca-pub-1", "places": [] }),
            "client",
        ),
        (
            json!({ "enabled": true, "client": client, "places": [place("HOME", "NETWORK", Value::Null)] }),
            "slot",
        ),
        (
            json!({ "enabled": true, "client": client, "places": [place("HOME", "NETWORK", json!("\"><script>"))] }),
            "slot",
        ),
        (
            json!({ "enabled": true, "client": client, "places": [place("CHAPTER_END", "OWN_FIRST", json!("1234567890"))] }),
            "places",
        ),
        (
            json!({ "enabled": true, "client": client, "places": [home, home] }),
            "places",
        ),
    ] {
        let r = app.as_user(&admin, set, json!({ "i": input })).await;
        assert_eq!(field(&r), wrong, "{input}");
    }

    let good = json!({ "enabled": true, "client": client, "places": [
        home, place("CATALOG", "OWN_FIRST", json!("2234567890")), place("WORK", "NETWORK", json!("3234567890")),
    ] });
    let mut r = Value::Null;
    for _ in 0..2 {
        r = data(app.as_user(&admin, set, json!({ "i": good })).await)["saveAdNetwork"].clone();
    }
    assert_eq!(r["places"][3], place("CHAPTER_END", "OWN", Value::Null));
    let logged: i64 = count(
        &pool,
        "SELECT count(*) FROM audit_logs WHERE action = 'ads.network_updated'",
    )
    .await;
    assert_eq!(logged, 1);

    let slug: String =
        sqlx::query_scalar("SELECT slug FROM works WHERE publication_status = 'published' LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    // (own ad, ad unit of the network)
    let at = async |who: Option<&Session>, p: &str| {
        let r = app
            .gql_with(
                AD,
                json!({ "p": p, "w": slug }),
                who.map(|s| s.access.as_str()),
            )
            .await;
        let r = data(r)["adPlace"].clone();
        (
            !r["ad"].is_null(),
            r["network"]["slot"].as_str().map(str::to_owned),
        )
    };
    assert_eq!(at(None, "HOME").await, (false, None), "ads are off");
    data(
        app.as_user(
            &admin,
            "mutation { setAdsEnabled(enabled: true) }",
            json!({}),
        )
        .await,
    );
    sqlx::query("UPDATE works SET content_rating = 'safe'")
        .execute(&pool)
        .await
        .unwrap();
    for (p, slot) in [
        ("HOME", Some("1234567890")),
        ("CATALOG", Some("2234567890")),
        ("WORK", Some("3234567890")),
        ("CHAPTER_END", None),
    ] {
        assert_eq!(at(None, p).await, (false, slot.map(str::to_owned)), "{p}");
    }
    sqlx::query("UPDATE site_settings SET adult_works = true")
        .execute(&pool)
        .await
        .unwrap();
    for rating in [
        "UPDATE works SET content_rating = 'suggestive'",
        "UPDATE works SET content_rating = 'mature'",
    ] {
        sqlx::query(rating).execute(&pool).await.unwrap();
        assert_eq!(at(None, "WORK").await, (false, None), "{rating}");
    }

    // an own ad takes the place in "own first", and stands by in "network"
    let mut i = input();
    i["positions"] = json!(["HOME", "CATALOG"]);
    data(save(&app, &admin, None, i, &[("image", png(728, 90))]).await);
    assert_eq!(at(None, "CATALOG").await, (true, None));
    assert_eq!(at(None, "HOME").await, (true, Some("1234567890".into())));

    let reader = app.register("leitora").await;
    let give = "mutation { grantCourtesy(username: \"leitora\", days: 30, note: \"\") }";
    data(app.as_user(&admin, give, json!({})).await);
    assert_eq!(at(Some(&reader), "HOME").await, (false, None));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn banners_go_where_they_may_in_the_site_and_in_the_app(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let set = "mutation($i: AdsterraInput!) { saveAdsterra(input: $i) { site app places { position source phoneKey phoneTall wideKey } } }";
    let (a, b) = ("0123456789abcdef0123456789abcdef", "f".repeat(32));
    let place = |p: &str, s: &str, phone: Value, tall: bool, wide: Value| json!({ "position": p, "source": s, "phoneKey": phone, "phoneTall": tall, "wideKey": wide });
    let home = place("HOME", "NETWORK", json!(a), false, json!(b));
    for (places, wrong) in [
        (
            json!([place("HOME", "NETWORK", Value::Null, false, json!(b))]),
            "phoneKey",
        ),
        (
            json!([place(
                "HOME",
                "OWN",
                json!("\"><script>"),
                false,
                Value::Null
            )]),
            "phoneKey",
        ),
        (
            json!([place(
                "HOME",
                "NETWORK",
                json!(a),
                false,
                json!("F".repeat(32))
            )]),
            "wideKey",
        ),
        (json!([home, home]), "places"),
    ] {
        let i = json!({ "site": true, "app": false, "places": places });
        let r = app.as_user(&admin, set, json!({ "i": i })).await;
        assert_eq!(field(&r), wrong, "{i}");
    }

    let setup = |site: bool, in_app: bool| {
        json!({ "i": { "site": site, "app": in_app, "places": [home,
        place("CATALOG", "OWN_FIRST", json!(a), false, Value::Null), place("CHAPTER_END", "NETWORK", json!(b), true, Value::Null)] } })
    };
    for _ in 0..2 {
        let r = data(app.as_user(&admin, set, setup(true, false)).await);
        assert_eq!(r["saveAdsterra"]["places"][2]["source"], "OWN");
    }
    let logged = "SELECT count(*) FROM audit_logs WHERE action = 'ads.adsterra_updated'";
    assert_eq!(count(&pool, logged).await, 1);

    // one network at a time in the site, whichever comes first
    let google = "mutation($e: Boolean!) { saveAdNetwork(input: { enabled: $e, client: \"ca-pub-1234567890123456\", places: [] }) { enabled } }";
    let r = app.as_user(&admin, google, json!({ "e": true })).await;
    assert_eq!(error_code(&r), "CONFLICT");
    data(app.as_user(&admin, set, setup(false, true)).await);
    data(app.as_user(&admin, google, json!({ "e": true })).await);
    let r = app.as_user(&admin, set, setup(true, true)).await;
    assert_eq!(error_code(&r), "CONFLICT");
    data(app.as_user(&admin, google, json!({ "e": false })).await);
    data(app.as_user(&admin, set, setup(true, false)).await);

    let slug: String = sqlx::query_scalar(
        "UPDATE works SET content_rating = 'safe' WHERE id = (SELECT id FROM works WHERE publication_status = 'published' LIMIT 1) RETURNING slug",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let q = "query($p: AdPosition!, $w: String, $a: Boolean!) { adPlace(position: $p, workSlug: $w, app: $a) { ad { id } banner { phone { key width height } wide { key width height } } } }";
    let at = async |who: Option<&Session>, p: &str, in_app: bool| {
        let v = json!({ "p": p, "w": slug, "a": in_app });
        let r = app.gql_with(q, v, who.map(|s| s.access.as_str())).await;
        data(r)["adPlace"]["banner"].clone()
    };
    assert_eq!(at(None, "HOME", false).await, Value::Null, "ads are off");
    let on = "mutation { setAdsEnabled(enabled: true) }";
    data(app.as_user(&admin, on, json!({})).await);
    assert_eq!(
        at(None, "HOME", false).await,
        json!({ "phone": { "key": a, "width": 320, "height": 50 }, "wide": { "key": b, "width": 728, "height": 90 } })
    );
    assert_eq!(
        at(None, "CHAPTER_END", false).await,
        json!({ "phone": { "key": b, "width": 300, "height": 250 }, "wide": null })
    );
    assert_eq!(at(None, "WORK", false).await, Value::Null);
    assert_eq!(at(None, "HOME", true).await, Value::Null, "not in the app");
    data(app.as_user(&admin, set, setup(false, true)).await);
    assert_eq!(at(None, "HOME", false).await, Value::Null);
    assert_eq!(at(None, "HOME", true).await["phone"]["key"], a);

    // reading a work that isn't for everyone
    sqlx::query("UPDATE works SET content_rating = 'suggestive'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(at(None, "CHAPTER_END", true).await, Value::Null);

    let mut i = input();
    i["positions"] = json!(["CATALOG"]);
    assert!(at(None, "CATALOG", true).await.is_object());
    data(save(&app, &admin, None, i, &[("image", png(728, 90))]).await);
    assert_eq!(
        at(None, "CATALOG", true).await,
        Value::Null,
        "the own one first"
    );

    let reader = app.register("leitora").await;
    let give = "mutation { grantCourtesy(username: \"leitora\", days: 30, note: \"\") }";
    data(app.as_user(&admin, give, json!({})).await);
    assert_eq!(at(Some(&reader), "HOME", true).await, Value::Null);
}
