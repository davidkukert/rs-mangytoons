//! Filling in a new work from a public catalog.

use serde_json::{json, Value};
use sqlx::PgPool;

use crate::common::{data, error_code, Session, TestApp};

const SEARCH: &str = "query($s: WorkSource!, $t: String!) { searchWorkSource(source: $s, text: $t) { source problem hits { externalId title type releaseYear status } } }";
const WORK: &str = "query($s: WorkSource!, $i: String!) { sourceWork(source: $s, externalId: $i) { problem work { url title altTitles synopsis type status originalLanguage originCountry releaseYear contentRating readingDirection hasCover genres { name id } categories { name id } tags { name id } authors { name id } artists { name id } lookalikes { id title isSame isDeleted } } } }";
const SET: &str =
    "mutation($s: WorkSource!, $e: Boolean!) { setWorkSource(source: $s, enabled: $e) }";
const CREATE: &str = "mutation($i: CreateWorkInput!) { createWork(input: $i) { id publicationStatus synopsisUntranslated } }";

async fn call(app: &TestApp, s: &Session, q: &str, v: Value) -> Value {
    app.gql_with(q, v, Some(&s.access)).await
}

async fn turn_on(app: &TestApp, admin: &Session, source: &str) {
    data(call(app, admin, SET, json!({ "s": source, "e": true })).await);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn sources_start_off_and_only_admins_turn_them_on(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("edita", "editor").await;
    let reader = app.register("leitora").await;

    let list = "{ workSources { source enabled } }";
    let off = json!([{ "source": "ANILIST", "enabled": false }, { "source": "MANGAUPDATES", "enabled": false }]);
    assert_eq!(
        data(call(&app, &editor, list, json!({})).await)["workSources"],
        off
    );
    let r = data(
        call(
            &app,
            &editor,
            SEARCH,
            json!({ "s": "ANILIST", "t": "light" }),
        )
        .await,
    );
    assert_eq!(r["searchWorkSource"]["problem"], "TURNED_OFF");
    let r = data(call(&app, &editor, WORK, json!({ "s": "ANILIST", "i": "101" })).await);
    assert_eq!(r["sourceWork"]["problem"], "TURNED_OFF");

    let on = json!({ "s": "ANILIST", "e": true });
    assert_eq!(
        error_code(&call(&app, &editor, SET, on.clone()).await),
        "FORBIDDEN"
    );
    data(call(&app, &admin, SET, on.clone()).await);
    data(call(&app, &admin, SET, on).await);
    let r = data(call(&app, &editor, list, json!({})).await);
    assert_eq!(r["workSources"][0]["enabled"], true);
    let logged: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'source.enabled'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(logged, 1, "repeating it changes nothing");

    for (q, v) in [
        (list, json!({})),
        (SEARCH, json!({ "s": "ANILIST", "t": "light" })),
        (WORK, json!({ "s": "ANILIST", "i": "101" })),
        (
            "{ sourceCover(source: ANILIST, externalId: \"101\") { base64 } }",
            json!({}),
        ),
    ] {
        assert_eq!(
            error_code(&call(&app, &reader, q, v.clone()).await),
            "FORBIDDEN",
            "{q}"
        );
        assert_eq!(error_code(&app.gql(q, v).await), "UNAUTHENTICATED", "{q}");
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn finds_by_name_and_by_link(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    turn_on(&app, &admin, "ANILIST").await;
    let search = |t: &'static str| {
        let (app, admin) = (&app, &admin);
        async move {
            data(call(app, admin, SEARCH, json!({ "s": "ANILIST", "t": t })).await)
                ["searchWorkSource"]
                .clone()
        }
    };
    let r = search("lightHOUSE").await;
    assert_eq!(
        r["hits"],
        json!([{ "externalId": "101", "title": "The Lighthouse Courier", "type": "MANGA", "releaseYear": 2021, "status": "ONGOING" }])
    );
    assert_eq!(search("nada assim").await["hits"], json!([]));
    assert_eq!(search("fora do ar").await["problem"], "UNAVAILABLE");

    let r = search("https://anilist.co/manga/102/Night/").await;
    assert_eq!(
        (&r["source"], &r["hits"][0]["title"]),
        (&json!("ANILIST"), &json!("Night Market Oath"))
    );
    assert_eq!(
        search("https://anilist.co/manga/999").await["problem"],
        "NOT_FOUND"
    );
    // the link decides the source, and that one is off
    let r = search("https://www.mangaupdates.com/series/2t/x").await;
    assert_eq!(
        (&r["source"], &r["problem"]),
        (&json!("MANGAUPDATES"), &json!("TURNED_OFF"))
    );
    turn_on(&app, &admin, "MANGAUPDATES").await;
    assert_eq!(
        search("https://www.mangaupdates.com/series/2t/x").await["hits"][0]["externalId"],
        "101"
    );

    let r = call(&app, &admin, SEARCH, json!({ "s": "ANILIST", "t": " a " })).await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    let r = call(&app, &admin, WORK, json!({ "s": "ANILIST", "i": "1 OR 1" })).await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn results_show_a_small_cover(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    turn_on(&app, &admin, "ANILIST").await;
    let q = "query($t: String!) { searchWorkSource(source: ANILIST, text: $t) { hits { externalId thumbnail { contentType base64 } } } }";
    // by name, by link, and of a work without a cover
    for (text, has) in [
        ("lighthouse", true),
        ("https://anilist.co/manga/101", true),
        ("night", false),
    ] {
        let r = data(call(&app, &admin, q, json!({ "t": text })).await);
        let t = &r["searchWorkSource"]["hits"][0]["thumbnail"];
        assert_eq!(t["contentType"] == "image/png", has, "{text}");
        assert_eq!(t.is_null(), !has, "{text}");
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_source_is_not_asked_too_much(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    turn_on(&app, &admin, "ANILIST").await;
    turn_on(&app, &admin, "MANGAUPDATES").await;
    let ask = |s: &'static str, t: String| {
        let (app, admin) = (&app, &admin);
        async move {
            data(call(app, admin, SEARCH, json!({ "s": s, "t": t })).await)["searchWorkSource"]
                ["problem"]
                .clone()
        }
    };
    for i in 0..25 {
        assert_eq!(ask("ANILIST", format!("nome {i}")).await, Value::Null);
    }
    assert_eq!(ask("ANILIST", "outro nome".into()).await, "BUSY");
    assert_eq!(
        ask("ANILIST", "NOME 3".into()).await,
        Value::Null,
        "already known"
    );
    assert_eq!(
        ask("MANGAUPDATES", "outro nome".into()).await,
        Value::Null,
        "each has its limit"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn proposes_a_work_in_the_words_of_this_catalog(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let admin = app.user_with_role("chefe", "admin").await;
    turn_on(&app, &admin, "ANILIST").await;
    let ask = json!({ "s": "ANILIST", "i": "101" });
    let r = data(call(&app, &admin, WORK, ask.clone()).await);
    let w = &r["sourceWork"]["work"];
    assert_eq!(w["url"], "https://anilist.co/manga/101");
    assert_eq!(
        (&w["type"], &w["readingDirection"], &w["contentRating"]),
        (&json!("MANGA"), &json!("RTL"), &json!("SAFE"))
    );
    assert_eq!(w["hasCover"], true);
    assert_eq!(w["lookalikes"], json!([]));
    let seed = |n: &str| format!("0193f000-0000-7000-8000-000000000{n}");
    assert_eq!(
        w["genres"],
        json!([{ "name": "Fantasia", "id": seed("105") }, { "name": "Mistério", "id": seed("109") }])
    );
    assert_eq!(
        w["categories"],
        json!([{ "name": "Seinen", "id": seed("202") }])
    );
    assert_eq!(
        w["tags"],
        json!([{ "name": "Magia", "id": seed("301") }, { "name": "Lighthouses", "id": null }])
    );
    assert_eq!(
        w["authors"][0]["id"],
        seed("401"),
        "the family name may come first"
    );
    assert_eq!(
        w["artists"],
        json!([{ "name": "Nao Fictional", "id": null }])
    );
    let works: i64 = sqlx::query_scalar("SELECT count(*) FROM works WHERE title LIKE 'The Light%'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(works, 0, "nothing is saved by looking");

    let input = json!({
        "title": "O Mensageiro dos Faróis", "type": "MANGA", "altTitles": ["The Lighthouse Courier"],
        "synopsis": w["synopsis"], "synopsisUntranslated": true,
        "source": { "source": "ANILIST", "externalId": "101" }
    });
    let made = data(call(&app, &admin, CREATE, json!({ "i": input })).await)["createWork"].clone();
    assert_eq!(
        (&made["publicationStatus"], &made["synopsisUntranslated"]),
        (&json!("DRAFT"), &json!(true))
    );
    let after: Value = sqlx::query_scalar(
        "SELECT changes->'after'->'source' FROM audit_logs WHERE action = 'work.created'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(after, json!({ "source": "anilist", "external_id": "101" }));

    // the same page again, and the same title in another page
    let same = data(call(&app, &admin, WORK, ask).await);
    let l = &same["sourceWork"]["work"]["lookalikes"];
    assert_eq!(
        *l,
        json!([{ "id": made["id"], "title": "O Mensageiro dos Faróis", "isSame": true, "isDeleted": false }])
    );
    turn_on(&app, &admin, "MANGAUPDATES").await;
    let other = data(
        call(
            &app,
            &admin,
            WORK,
            json!({ "s": "MANGAUPDATES", "i": "101" }),
        )
        .await,
    );
    assert_eq!(
        other["sourceWork"]["work"]["lookalikes"][0]["isSame"],
        false
    );

    let bad = json!({ "title": "X", "type": "MANGA", "source": { "source": "ANILIST", "externalId": "abc" } });
    assert_eq!(
        error_code(&call(&app, &admin, CREATE, json!({ "i": bad })).await),
        "BAD_USER_INPUT"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_synopsis_waits_for_a_translation(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("edita", "editor").await;
    let input = json!({ "title": "Importada", "type": "MANGA", "synopsis": "In English.", "synopsisUntranslated": true });
    let id =
        data(call(&app, &editor, CREATE, json!({ "i": input })).await)["createWork"]["id"].clone();
    let update = |i: Value| {
        let (app, editor, id) = (&app, &editor, &id);
        async move {
            let q = "mutation($id: ID!, $i: UpdateWorkInput!) { updateWork(id: $id, input: $i) { synopsisUntranslated } }";
            data(call(app, editor, q, json!({ "id": id, "i": i })).await)["updateWork"]
                ["synopsisUntranslated"]
                .clone()
        }
    };
    assert_eq!(update(json!({ "releaseYear": 2020 })).await, true);
    assert_eq!(update(json!({ "synopsis": "In English." })).await, true);
    assert_eq!(update(json!({ "synopsis": "Em português." })).await, false);
    assert_eq!(update(json!({ "synopsisUntranslated": true })).await, true);
    assert_eq!(update(json!({ "synopsis": "" })).await, false);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_cover_is_only_shown(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    turn_on(&app, &admin, "ANILIST").await;
    let q = "query($i: String!) { sourceCover(source: ANILIST, externalId: $i) { contentType base64 } }";
    let c = data(call(&app, &admin, q, json!({ "i": "101" })).await)["sourceCover"].clone();
    assert_eq!(c["contentType"], "image/png");
    assert!(c["base64"].as_str().unwrap().starts_with("iVBOR"));
    assert_eq!(
        data(call(&app, &admin, q, json!({ "i": "102" })).await)["sourceCover"],
        Value::Null
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_work_is_linked_to_its_sources_and_credits_them(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let reader = app.register("leitora").await;
    let work = "0193f000-0000-7000-8000-000000000501";
    let link = |s: &'static str, i: &'static str| json!({ "w": work, "l": { "source": s, "externalId": i } });
    let add = "mutation($w: ID!, $l: WorkSourceInput!) { linkWorkSource(workId: $w, link: $l) }";
    let del = "mutation($w: ID!, $s: WorkSource!) { unlinkWorkSource(workId: $w, source: $s) }";
    let credits = || async {
        let q = "query($w: ID!) { work(id: $w) { sources { source url } } }";
        data(app.gql(q, json!({ "w": work })).await)["work"]["sources"].clone()
    };

    assert_eq!(
        data(call(&app, &admin, add, link("ANILIST", "101")).await)["linkWorkSource"],
        "TURNED_OFF"
    );
    turn_on(&app, &admin, "ANILIST").await;
    turn_on(&app, &admin, "MANGAUPDATES").await;
    assert_eq!(
        data(call(&app, &admin, add, link("ANILIST", "999")).await)["linkWorkSource"],
        "NOT_FOUND"
    );
    assert_eq!(credits().await, json!([]));
    for l in [
        link("ANILIST", "102"),
        link("ANILIST", "101"),
        link("MANGAUPDATES", "101"),
    ] {
        assert_eq!(
            data(call(&app, &admin, add, l).await)["linkWorkSource"],
            Value::Null
        );
    }
    let both = json!([
        { "source": "ANILIST", "url": "https://anilist.co/manga/101" },
        { "source": "MANGAUPDATES", "url": "https://www.mangaupdates.com/series/2t" }
    ]);
    assert_eq!(credits().await, both, "one page of each");
    // turning a source off doesn't take the credit away
    data(call(&app, &admin, SET, json!({ "s": "ANILIST", "e": false })).await);
    assert_eq!(credits().await, both);

    let one = json!({ "w": work, "s": "ANILIST" });
    for (q, v) in [(add, link("MANGAUPDATES", "102")), (del, one.clone())] {
        assert_eq!(
            error_code(&call(&app, &reader, q, v.clone()).await),
            "FORBIDDEN"
        );
        assert_eq!(error_code(&app.gql(q, v).await), "UNAUTHENTICATED");
    }
    data(call(&app, &admin, del, one.clone()).await);
    data(call(&app, &admin, del, one).await);
    assert_eq!(credits().await.as_array().unwrap().len(), 1);
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE entity_id = $1::uuid ORDER BY created_at, id",
    )
    .bind(work)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        actions,
        [
            "work.source_linked",
            "work.source_linked",
            "work.source_linked",
            "work.source_unlinked"
        ]
    );

    let missing = json!({ "w": "0193f000-0000-7000-8000-0000000009ff", "s": "ANILIST" });
    assert_eq!(
        error_code(&call(&app, &admin, del, missing).await),
        "NOT_FOUND"
    );
}
