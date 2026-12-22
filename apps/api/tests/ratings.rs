//! Ratings of works and the reading performance shown in the panel.

mod common;

use common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const OTHER: &str = "0193f000-0000-7000-8000-000000000502";
const DRAFT_WORK: &str = "0193f000-0000-7000-8000-000000000505";
const RATE: &str = "mutation($w: ID!, $s: Int!) { rateWork(workId: $w, score: $s) { ratingCount ratingAverage viewer { rating canRate } } }";
const REMOVE: &str = "mutation($w: ID!) { removeRating(workId: $w) { ratingCount ratingAverage viewer { rating canRate } } }";
const WORK_Q: &str =
    "query($w: ID!) { work(id: $w) { ratingCount ratingAverage updatedAt viewer { rating canRate } } }";
const INSIGHTS: &str = "query($w: ID!) { workInsights(workId: $w) { readers readersLast30Days favorites library { total reading dropped } ratingCount ratingAverage ratingDistribution chapters { id displayNumber readers finished stopped } } }";

async fn work(app: &TestApp, s: &Session, id: &str) -> Value {
    data(app.as_user(s, WORK_Q, json!({ "w": id })).await)["work"].clone()
}

/// Published chapters of a work, in reading order.
async fn chapters(app: &TestApp, work: &str) -> Vec<String> {
    sqlx::query_scalar("SELECT id::text FROM chapters WHERE work_id = $1::uuid AND publication_status = 'published' AND deleted_at IS NULL ORDER BY position, id")
        .bind(work)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn read(app: &TestApp, s: &Session, chapter: &str, completed: bool) {
    data(
        app.as_user(
            s,
            "mutation($i: ReadingProgressInput!) { updateReadingProgress(input: $i) { applied } }",
            json!({ "i": { "chapterId": chapter, "pageNumber": 1, "completed": completed, "clientUpdatedAt": chrono::Utc::now().to_rfc3339() } }),
        )
        .await,
    );
}

/// `n` accounts that finished a chapter of `work`, straight in the database.
async fn fans(app: &TestApp, prefix: &str, n: i32, work: &str) {
    sqlx::query(
        "WITH u AS (INSERT INTO users (id, email, username, display_name, password_hash) \
           SELECT gen_random_uuid(), $1 || i || '@example.com', $1 || i, 'F', 'x' FROM generate_series(1, $2) i RETURNING id) \
         INSERT INTO reading_history (user_id, chapter_id, work_id, page_number, completed) \
         SELECT u.id, c.id, c.work_id, 1, true FROM u, \
           (SELECT id, work_id FROM chapters WHERE work_id = $3::uuid AND publication_status = 'published' ORDER BY position LIMIT 1) c",
    )
    .bind(prefix)
    .bind(n)
    .bind(work)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn rate_all(app: &TestApp, prefix: &str, work: &str, score: i32) {
    sqlx::query("INSERT INTO ratings (user_id, work_id, score) SELECT id, $2::uuid, $3 FROM users WHERE username ~ ('^' || $1 || '[0-9]+$')")
        .bind(prefix)
        .bind(work)
        .bind(score as i16)
        .execute(&app.pool)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn only_who_finished_a_chapter_rates(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let first = chapters(&app, WORK).await[0].clone();
    let rate = |s: i32| app.as_user(&alice, RATE, json!({ "w": WORK, "s": s }));

    let res = app.gql(RATE, json!({ "w": WORK, "s": 8 })).await;
    assert_eq!(error_code(&res), "UNAUTHENTICATED");
    assert_eq!(error_code(&rate(8).await), "CONFLICT");
    read(&app, &alice, &first, false).await;
    assert_eq!(error_code(&rate(8).await), "CONFLICT");
    assert_eq!(work(&app, &alice, WORK).await["viewer"]["canRate"], false);

    read(&app, &alice, &first, true).await;
    let before = work(&app, &alice, WORK).await;
    assert_eq!(before["viewer"]["canRate"], true);
    for bad in [0, 11, -1] {
        assert_eq!(error_code(&rate(bad).await), "BAD_USER_INPUT");
    }
    let res = app
        .as_user(&alice, RATE, json!({ "w": DRAFT_WORK, "s": 8 }))
        .await;
    assert_eq!(error_code(&res), "NOT_FOUND");

    // one rating per account, the last one wins, and no average yet
    for s in [8, 8, 3] {
        let r = data(rate(s).await)["rateWork"].clone();
        assert_eq!(r["ratingCount"], 1);
        assert!(r["ratingAverage"].is_null());
        assert_eq!(r["viewer"]["rating"], s);
    }
    assert_eq!(
        work(&app, &alice, WORK).await["updatedAt"],
        before["updatedAt"],
        "a rating is not an update of the work"
    );

    // forgetting the history does not lock the rating
    data(
        app.as_user(&alice, "mutation { clearReadingHistory }", json!({}))
            .await,
    );
    assert_eq!(data(rate(9).await)["rateWork"]["viewer"]["rating"], 9);
    for _ in 0..2 {
        let r =
            data(app.as_user(&alice, REMOVE, json!({ "w": WORK })).await)["removeRating"].clone();
        assert_eq!(r["ratingCount"], 0);
        assert!(r["viewer"]["rating"].is_null());
        assert_eq!(r["viewer"]["canRate"], false);
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn totals_follow_concurrent_ratings_and_removed_accounts(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    fans(&app, "fan", 40, WORK).await;
    let users: Vec<uuid::Uuid> = sqlx::query_scalar("SELECT id FROM users ORDER BY username")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    let work_id: uuid::Uuid = WORK.parse().unwrap();
    let mut tasks = tokio::task::JoinSet::new();
    for (i, id) in users.iter().enumerate() {
        for score in [1, (i % 10) as i32 + 1] {
            let (app, id) = (app.app.clone(), *id);
            tasks.spawn(async move {
                let actor = application::Actor {
                    user_id: Some(id),
                    ..application::Actor::anonymous()
                };
                app.rate_work(&actor, work_id, score).await.unwrap();
            });
        }
    }
    while let Some(r) = tasks.join_next().await {
        r.unwrap();
    }
    let check = || async {
        let (count, sum, n, s): (i64, i64, i64, i64) = sqlx::query_as(
            "SELECT w.rating_count, w.rating_sum, (SELECT count(*) FROM ratings WHERE work_id = w.id), \
               (SELECT coalesce(sum(score), 0) FROM ratings WHERE work_id = w.id)::bigint FROM works w WHERE id = $1",
        )
        .bind(work_id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
        assert_eq!((count, sum), (n, s));
        count
    };
    assert_eq!(check().await, 40);
    sqlx::query("DELETE FROM users WHERE id = ANY($1)")
        .bind(&users[..15])
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(check().await, 25);
    sqlx::query("DELETE FROM works WHERE id = $1")
        .bind(work_id)
        .execute(&app.pool)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn best_rated_order_needs_enough_ratings(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    // 4 perfect scores: hidden; 5 perfect: shown; 60 of 9: many good ones win
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id::text FROM works WHERE publication_status = 'published' ORDER BY id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    for (prefix, n, work, score) in [
        ("few", 4, &ids[0], 10),
        ("five", 5, &ids[1], 10),
        ("many", 60, &ids[2], 9),
        ("bad", 30, &ids[3], 2),
    ] {
        fans(&app, prefix, n, work).await;
        rate_all(&app, prefix, work, score).await;
    }
    let q = "query($a: String) { works(sort: TOP_RATED, first: 1, after: $a) { pageInfo { endCursor } nodes { id ratingAverage } } }";
    let (mut order, mut after) = (Vec::new(), Value::Null);
    for _ in 0..4 {
        let d = data(app.gql(q, json!({ "a": after })).await)["works"].clone();
        order.push((
            d["nodes"][0]["id"].as_str().unwrap().to_string(),
            d["nodes"][0]["ratingAverage"].as_f64(),
        ));
        after = d["pageInfo"]["endCursor"].clone();
    }
    assert_eq!(
        order,
        [
            (ids[2].clone(), Some(9.0)),
            (ids[1].clone(), Some(10.0)),
            (ids[3].clone(), Some(2.0)),
            (ids[0].clone(), None),
        ]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn insights_show_where_readers_stop(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let reader = app.register("reader1").await;
    let chapter = chapters(&app, WORK).await;
    assert_eq!(chapter.len(), 3);

    let res = app.gql(INSIGHTS, json!({ "w": WORK })).await;
    assert_eq!(error_code(&res), "UNAUTHENTICATED");
    let res = app.as_user(&reader, INSIGHTS, json!({ "w": WORK })).await;
    assert_eq!(error_code(&res), "FORBIDDEN");
    let missing = json!({ "w": "0193f000-0000-7000-8000-0000000fffff" });
    let res = app.as_user(&editor, INSIGHTS, missing).await;
    assert_eq!(error_code(&res), "NOT_FOUND");

    let get = |w: &'static str| {
        let (app, editor) = (&app, &editor);
        async move {
            data(app.as_user(editor, INSIGHTS, json!({ "w": w })).await)["workInsights"].clone()
        }
    };
    let empty = get(OTHER).await;
    assert_eq!(empty["readers"], 0);
    assert!(empty["ratingAverage"].is_null());
    assert_eq!(
        empty["ratingDistribution"],
        json!([0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    );

    // reader1 stopped in the first; gone finished everything; here is still reading
    read(&app, &reader, &chapter[0], true).await;
    let gone = app.register("gone1").await;
    for c in &chapter {
        read(&app, &gone, c, true).await;
    }
    sqlx::query("UPDATE reading_progress SET updated_at = now() - interval '20 days'")
        .execute(&app.pool)
        .await
        .unwrap();
    let here = app.register("here1").await;
    read(&app, &here, &chapter[1], false).await;
    data(
        app.as_user(&reader, RATE, json!({ "w": WORK, "s": 4 }))
            .await,
    );
    data(app.as_user(&gone, RATE, json!({ "w": WORK, "s": 9 })).await);

    let i = get(WORK).await;
    assert_eq!(i["readers"], 3);
    assert_eq!(i["readersLast30Days"], 3);
    assert_eq!(i["ratingCount"], 2);
    assert_eq!(i["ratingAverage"], 6.5);
    assert_eq!(
        i["ratingDistribution"],
        json!([0, 0, 0, 1, 0, 0, 0, 0, 1, 0])
    );
    let rows: Vec<_> = i["chapters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["readers"].as_i64().unwrap(),
                c["finished"].as_i64().unwrap(),
                c["stopped"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(rows, [(2, 2, 1), (2, 1, 0), (1, 1, 0)]);
}
