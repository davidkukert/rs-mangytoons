//! Library, favorites, reading progress (sync/conflicts), history and stats.

mod common;

use std::sync::Arc;

use chrono::{Duration, Utc};
use common::{data, error_code, session_from, Session, TestApp, PASSWORD};
use serde_json::{json, Value};
use sqlx::PgPool;

const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const OTHER_WORK: &str = "0193f000-0000-7000-8000-000000000502";
const DRAFT_WORK: &str = "0193f000-0000-7000-8000-000000000505";
const CH1: &str = "0193f000-0000-7000-8000-000000000601";
const CH2: &str = "0193f000-0000-7000-8000-000000000602";

const PROGRESS: &str = "mutation($i: ReadingProgressInput!) { updateReadingProgress(input: $i) { applied progress { pageNumber completed version deviceId chapter { id } } } }";

/// Seeded chapters have no pages; give them some so page numbers validate.
async fn app_with_pages(pool: PgPool) -> TestApp {
    let app = TestApp::seeded(pool).await;
    sqlx::query("UPDATE chapters SET page_count = 20")
        .execute(&app.pool)
        .await
        .unwrap();
    app
}

fn at(secs: i64) -> String {
    (Utc::now() - Duration::hours(1) + Duration::seconds(secs)).to_rfc3339()
}

async fn progress(
    app: &TestApp,
    s: &Session,
    chapter: &str,
    page: i32,
    when: &str,
    device: &str,
) -> Value {
    let res = app
        .as_user(
            s,
            PROGRESS,
            json!({ "i": { "chapterId": chapter, "pageNumber": page, "clientUpdatedAt": when, "deviceId": device } }),
        )
        .await;
    data(res)["updateReadingProgress"].clone()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn library_and_favorites_are_private_and_idempotent(pool: PgPool) {
    let app = app_with_pages(pool).await;
    let alice = app.register("alice").await;
    let bob = app.register("bob1").await;

    let set = "mutation($w: ID!, $s: LibraryStatus!) { setLibraryStatus(workId: $w, status: $s) { status work { slug } } }";
    data(
        app.as_user(&alice, set, json!({ "w": WORK, "s": "PLAN_TO_READ" }))
            .await,
    );
    let d = data(
        app.as_user(&alice, set, json!({ "w": WORK, "s": "READING" }))
            .await,
    );
    assert_eq!(d["setLibraryStatus"]["status"], "READING");
    data(
        app.as_user(&alice, set, json!({ "w": OTHER_WORK, "s": "COMPLETED" }))
            .await,
    );
    for _ in 0..2 {
        data(
            app.as_user(
                &alice,
                "mutation($w: ID!) { addFavorite(workId: $w) { work { slug } } }",
                json!({ "w": WORK }),
            )
            .await,
        );
    }

    let mine = "query { myLibrary { totalCount nodes { status work { id } } } myFavorites { totalCount nodes { work { id } } } }";
    let d = data(app.as_user(&alice, mine, json!({})).await);
    assert_eq!(d["myLibrary"]["totalCount"], 2);
    assert_eq!(d["myFavorites"]["totalCount"], 1);
    let d = data(
        app.as_user(
            &alice,
            "query { myLibrary(status: COMPLETED) { nodes { work { id } } } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(d["myLibrary"]["nodes"][0]["work"]["id"], OTHER_WORK);

    // other accounts see nothing of it; anonymous is rejected
    let d = data(app.as_user(&bob, mine, json!({})).await);
    assert_eq!(d["myLibrary"]["totalCount"], 0);
    assert_eq!(d["myFavorites"]["totalCount"], 0);
    assert_eq!(
        error_code(&app.gql(mine, json!({})).await),
        "UNAUTHENTICATED"
    );
    let res = app
        .gql(
            "mutation($w: ID!) { addFavorite(workId: $w) { createdAt } }",
            json!({ "w": WORK }),
        )
        .await;
    assert_eq!(error_code(&res), "UNAUTHENTICATED");

    // viewer state on the work
    let q = "query($w: ID!) { work(id: $w) { favoriteCount viewer { inLibrary libraryStatus isFavorite progress { pageNumber } } } }";
    let d = data(app.as_user(&alice, q, json!({ "w": WORK })).await);
    assert_eq!(d["work"]["favoriteCount"], 1);
    assert_eq!(d["work"]["viewer"]["libraryStatus"], "READING");
    assert_eq!(d["work"]["viewer"]["isFavorite"], true);
    let d = data(app.as_user(&bob, q, json!({ "w": WORK })).await);
    assert_eq!(d["work"]["viewer"]["inLibrary"], false);
    assert!(data(app.gql(q, json!({ "w": WORK })).await)["work"]["viewer"].is_null());

    // hidden works cannot be added
    let res = app
        .as_user(&alice, set, json!({ "w": DRAFT_WORK, "s": "READING" }))
        .await;
    assert_eq!(error_code(&res), "NOT_FOUND");

    // removal is idempotent
    let rm = "mutation($w: ID!) { removeFromLibrary(workId: $w) removeFavorite(workId: $w) }";
    let d = data(app.as_user(&alice, rm, json!({ "w": WORK })).await);
    assert_eq!(
        d,
        json!({ "removeFromLibrary": true, "removeFavorite": true })
    );
    let d = data(app.as_user(&alice, rm, json!({ "w": WORK })).await);
    assert_eq!(
        d,
        json!({ "removeFromLibrary": false, "removeFavorite": false })
    );

    // unpublishing a work hides it from the library listing
    sqlx::query("UPDATE works SET publication_status = 'draft' WHERE id = $1::uuid")
        .bind(OTHER_WORK)
        .execute(&app.pool)
        .await
        .unwrap();
    let d = data(app.as_user(&alice, mine, json!({})).await);
    assert_eq!(d["myLibrary"]["totalCount"], 0);
}

/// Titles of one library page and its end cursor.
async fn library_page(
    app: &TestApp,
    s: &Session,
    sort: &str,
    after: Value,
) -> (Vec<String>, Value) {
    let q = "query($s: LibrarySort, $a: String) { myLibrary(sort: $s, first: 2, after: $a) { pageInfo { endCursor } nodes { work { title } } } }";
    let d = data(app.as_user(s, q, json!({ "s": sort, "a": after })).await);
    let titles = d["myLibrary"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["work"]["title"].as_str().unwrap().to_owned())
        .collect();
    (titles, d["myLibrary"]["pageInfo"]["endCursor"].clone())
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn library_sorts_and_paginates(pool: PgPool) {
    let app = app_with_pages(pool).await;
    let s = app.register("sorter").await;
    let set = "mutation($w: ID!) { setLibraryStatus(workId: $w, status: READING) { status } }";
    for n in [503, 501, 504, 502] {
        let w = format!("0193f000-0000-7000-8000-000000000{n}");
        data(app.as_user(&s, set, json!({ "w": w })).await);
    }
    // a fixed order of the newest chapters: 502, 504, 501, 503 (never)
    sqlx::query(
        "UPDATE works SET last_chapter_at = CASE id::text \
           WHEN '0193f000-0000-7000-8000-000000000502' THEN now() - interval '1 hour' \
           WHEN '0193f000-0000-7000-8000-000000000504' THEN now() - interval '2 hours' \
           WHEN '0193f000-0000-7000-8000-000000000501' THEN now() - interval '3 hours' \
           ELSE NULL END",
    )
    .execute(&app.pool)
    .await
    .unwrap();

    let (first, cursor) = library_page(&app, &s, "TITLE_ASC", Value::Null).await;
    let (second, _) = library_page(&app, &s, "TITLE_ASC", cursor.clone()).await;
    assert_eq!(
        [first, second].concat(),
        [
            "A Lâmina do Crepúsculo",
            "Café na Lua",
            "Jardim de Neon",
            "O Último Dragão de Jade"
        ]
    );

    // the default is the most recently changed entry first
    let (recent, _) = library_page(&app, &s, "UPDATED_DESC", Value::Null).await;
    assert_eq!(recent, ["Jardim de Neon", "Café na Lua"]);

    let (first, next) = library_page(&app, &s, "LATEST_CHAPTER", Value::Null).await;
    let (second, _) = library_page(&app, &s, "LATEST_CHAPTER", next).await;
    assert_eq!(
        [first, second].concat(),
        [
            "Jardim de Neon",
            "Café na Lua",
            "A Lâmina do Crepúsculo",
            "O Último Dragão de Jade"
        ]
    );

    // a cursor from another order is rejected
    let q =
        "query($a: String) { myLibrary(sort: LATEST_CHAPTER, first: 2, after: $a) { totalCount } }";
    assert_eq!(
        error_code(&app.as_user(&s, q, json!({ "a": cursor })).await),
        "BAD_USER_INPUT"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn progress_is_idempotent_and_last_writer_wins(pool: PgPool) {
    let app = app_with_pages(pool).await;
    let s = app.register("reader1").await;

    let p = progress(&app, &s, CH1, 3, &at(10), "phone").await;
    assert_eq!(p["applied"], true);
    assert_eq!(p["progress"]["version"], 1);

    // retry of the same update (e.g. network retry): no change
    let p = progress(&app, &s, CH1, 3, &at(10), "phone").await;
    assert_eq!(p["applied"], false);
    assert_eq!(p["progress"]["version"], 1);

    // stale update from an offline tablet: ignored, server state returned
    let p = progress(&app, &s, CH1, 1, &at(5), "tablet").await;
    assert_eq!(p["applied"], false);
    assert_eq!(p["progress"]["pageNumber"], 3);
    assert_eq!(p["progress"]["deviceId"], "phone");

    // newer update from the tablet wins
    let p = progress(&app, &s, CH2, 2, &at(20), "tablet").await;
    assert_eq!(p["applied"], true);
    assert_eq!(p["progress"]["version"], 2);
    assert_eq!(p["progress"]["chapter"]["id"], CH2);

    // validation and visibility
    let bad = app
        .as_user(
            &s,
            PROGRESS,
            json!({ "i": { "chapterId": CH1, "pageNumber": 21, "clientUpdatedAt": at(30) } }),
        )
        .await;
    assert_eq!(error_code(&bad), "BAD_USER_INPUT");
    sqlx::query("UPDATE chapters SET publication_status = 'draft' WHERE id = $1::uuid")
        .bind(CH2)
        .execute(&app.pool)
        .await
        .unwrap();
    let hidden = app
        .as_user(
            &s,
            PROGRESS,
            json!({ "i": { "chapterId": CH2, "pageNumber": 1, "clientUpdatedAt": at(40) } }),
        )
        .await;
    assert_eq!(error_code(&hidden), "NOT_FOUND");
    sqlx::query("UPDATE chapters SET publication_status = 'published' WHERE id = $1::uuid")
        .bind(CH2)
        .execute(&app.pool)
        .await
        .unwrap();
    let anon = app
        .gql(
            PROGRESS,
            json!({ "i": { "chapterId": CH1, "pageNumber": 1, "clientUpdatedAt": at(50) } }),
        )
        .await;
    assert_eq!(error_code(&anon), "UNAUTHENTICATED");

    // persists across logout/login (another session)
    data(app.as_user(&s, "mutation { logout }", json!({})).await);
    let res = app.login("reader1", PASSWORD).await;
    let s2 = session_from(&data(res)["login"]);
    let d = data(
        app.as_user(
            &s2,
            "query($w: ID!) { work(id: $w) { viewer { progress { pageNumber chapter { id } } } chapters { nodes { id readState { pageNumber completed } } } } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    assert_eq!(d["work"]["viewer"]["progress"]["pageNumber"], 2);
    assert_eq!(d["work"]["viewer"]["progress"]["chapter"]["id"], CH2);
    let chapters = d["work"]["chapters"]["nodes"].as_array().unwrap();
    assert_eq!(chapters[0]["readState"]["pageNumber"], 3);
    assert_eq!(chapters[1]["readState"]["pageNumber"], 2);
    assert!(chapters[2]["readState"].is_null());
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn concurrent_updates_keep_the_newest(pool: PgPool) {
    let app = Arc::new(app_with_pages(pool).await);
    let s = app.register("reader1").await;
    let seeded_views: i64 = sqlx::query_scalar("SELECT view_count FROM works WHERE id = $1::uuid")
        .bind(WORK)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let mut handles = Vec::new();
    for i in 1..=12 {
        let (app, s) = (app.clone(), s.clone());
        handles.push(tokio::spawn(async move {
            app.as_user(
                &s,
                PROGRESS,
                json!({ "i": { "chapterId": CH1, "pageNumber": i, "clientUpdatedAt": at(i as i64), "deviceId": format!("d{i}") } }),
            )
            .await
        }));
    }
    for h in handles {
        let res = h.await.unwrap();
        assert!(res.get("errors").is_none(), "{res}");
    }
    let d = data(
        app.as_user(
            &s,
            "query($w: ID!) { work(id: $w) { viewer { progress { pageNumber deviceId } } } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    assert_eq!(d["work"]["viewer"]["progress"]["pageNumber"], 12);
    assert_eq!(d["work"]["viewer"]["progress"]["deviceId"], "d12");
    let views: i64 = sqlx::query_scalar("SELECT view_count FROM works WHERE id = $1::uuid")
        .bind(WORK)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    // one view per (user, chapter), however many updates
    assert_eq!(views, seeded_views + 1);
    progress(&app, &s, CH1, 5, &at(100), "x").await;
    let after: i64 = sqlx::query_scalar("SELECT view_count FROM works WHERE id = $1::uuid")
        .bind(WORK)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(after, views);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn history_stats_continue_reading_and_reset(pool: PgPool) {
    let app = app_with_pages(pool).await;
    let s = app.register("reader1").await;
    progress(&app, &s, CH1, 20, &at(1), "web").await;
    app.as_user(
        &s,
        PROGRESS,
        json!({ "i": { "chapterId": CH1, "pageNumber": 20, "completed": true, "clientUpdatedAt": at(2) } }),
    )
    .await;
    progress(&app, &s, CH2, 4, &at(3), "web").await;
    progress(
        &app,
        &s,
        "0193f000-0000-7000-8000-000000000611",
        1,
        &at(4),
        "web",
    )
    .await;
    data(
        app.as_user(
            &s,
            "mutation($w: ID!) { addFavorite(workId: $w) { createdAt } }",
            json!({ "w": WORK }),
        )
        .await,
    );

    let d = data(
        app.as_user(
            &s,
            "query { myReadingHistory(first: 2) { totalCount pageInfo { hasNextPage } nodes { pageNumber completed chapter { id } } } \
               continueReading { work { id } pageNumber } \
               myReadingStats { chaptersCompleted chaptersStarted worksStarted pagesRead favorites lastReadAt activeDaysLast30 library { total } } }",
            json!({}),
        )
        .await,
    );
    let h = &d["myReadingHistory"];
    assert_eq!(h["totalCount"], 3);
    assert_eq!(h["pageInfo"]["hasNextPage"], true);
    assert_eq!(h["nodes"][1]["chapter"]["id"], CH2);
    let cont = d["continueReading"].as_array().unwrap();
    assert_eq!(cont.len(), 2);
    assert_eq!(cont[0]["work"]["id"], OTHER_WORK);
    assert_eq!(cont[1]["pageNumber"], 4);
    let st = &d["myReadingStats"];
    assert_eq!(st["chaptersCompleted"], 1);
    assert_eq!(st["chaptersStarted"], 3);
    assert_eq!(st["worksStarted"], 2);
    assert_eq!(st["pagesRead"], 25);
    assert_eq!(st["favorites"], 1);
    assert_eq!(st["activeDaysLast30"], 1);
    assert!(st["lastReadAt"].is_string());

    // completion is sticky in history even if the user goes back
    progress(&app, &s, CH1, 2, &at(5), "web").await;
    let d = data(
        app.as_user(&s, "query($w: ID!) { myReadingHistory(workId: $w) { nodes { completed chapter { id } } } }", json!({ "w": WORK }))
            .await,
    );
    let ch1 = d["myReadingHistory"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["chapter"]["id"] == CH1)
        .unwrap()
        .clone();
    assert_eq!(ch1["completed"], true);

    let d = data(
        app.as_user(
            &s,
            "mutation($w: ID!) { resetReadingProgress(workId: $w) }",
            json!({ "w": WORK }),
        )
        .await,
    );
    assert_eq!(d["resetReadingProgress"], true);
    let d = data(
        app.as_user(&s, "mutation { clearReadingHistory }", json!({}))
            .await,
    );
    assert_eq!(d["clearReadingHistory"], 1);
    let d = data(
        app.as_user(
            &s,
            "query { continueReading { work { id } } myReadingHistory { totalCount } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(d["continueReading"].as_array().unwrap().len(), 1);
    assert_eq!(d["myReadingHistory"]["totalCount"], 0);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn recommendations_follow_taste(pool: PgPool) {
    let app = app_with_pages(pool).await;
    let s = app.register("reader1").await;
    let q = "query { recommendedWorks(limit: 10) { id } }";
    let anon = data(app.gql(q, json!({})).await);
    assert_eq!(
        anon["recommendedWorks"].as_array().unwrap().len(),
        4,
        "published works only"
    );

    data(
        app.as_user(
            &s,
            "mutation($w: ID!) { addFavorite(workId: $w) { createdAt } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    let d = data(app.as_user(&s, q, json!({})).await);
    let ids: Vec<&str> = d["recommendedWorks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 3);
    assert!(!ids.contains(&WORK));
    assert!(!ids.contains(&DRAFT_WORK));
}
