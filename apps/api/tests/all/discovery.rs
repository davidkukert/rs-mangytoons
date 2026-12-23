//! The calendar of new chapters, and suggestions with a reason.

use crate::common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

/// Seeded published work.
const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const CALENDAR: &str = "query($d: Int!) { releaseCalendar(days: $d) { displayNumber scheduledAt freeAt work { id nextRelease { displayNumber } } } }";
const SUGGEST: &str = "{ recommendations(limit: 10) { work { id } because { id } wasRead } }";

async fn sql(app: &TestApp, q: &'static str) {
    sqlx::query(q).execute(&app.pool).await.unwrap();
}

async fn calendar(app: &TestApp, days: i32) -> Vec<Value> {
    data(app.gql(CALENDAR, json!({ "d": days })).await)["releaseCalendar"]
        .as_array()
        .unwrap()
        .clone()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_calendar_has_only_what_someone_chose_to_show(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    sql(&app, "INSERT INTO chapters (id, work_id, number, title, position, scheduled_at) VALUES \
        (gen_random_uuid(), '0193f000-0000-7000-8000-000000000501', 90, 'Segredo', 90, now() + interval '3 days'), \
        (gen_random_uuid(), '0193f000-0000-7000-8000-000000000501', 91, '', 91, now() + interval '20 days')").await;
    assert!(calendar(&app, 31).await.is_empty(), "off until chosen");

    let set = "mutation($id: ID!, $s: Boolean!) { updateWork(id: $id, input: { showSchedule: $s }) { showSchedule } }";
    let d = data(
        app.as_user(&admin, set, json!({ "id": WORK, "s": true }))
            .await,
    );
    assert_eq!(d["updateWork"]["showSchedule"], true);
    let week = calendar(&app, 7).await;
    assert_eq!(week.len(), 1);
    assert_eq!(week[0]["displayNumber"], "90");
    assert_eq!(week[0]["work"]["nextRelease"]["displayNumber"], "90");
    assert!(week[0]["freeAt"].is_null());
    assert_eq!(calendar(&app, 31).await.len(), 2);

    // subscribers first: everyone sees when it is for all
    sql(&app, "UPDATE billing_settings SET sales_enabled = true").await;
    sql(&app, "INSERT INTO early_access (work_id, days) VALUES ('0193f000-0000-7000-8000-000000000501', 5)").await;
    let c = calendar(&app, 7).await[0].clone();
    let at = |k: &str| chrono::DateTime::parse_from_rfc3339(c[k].as_str().unwrap()).unwrap();
    assert_eq!((at("freeAt") - at("scheduledAt")).num_days(), 5);

    // the title and the id of a draft are not there, and hidden works neither
    let title = "{ releaseCalendar { title } }";
    assert_eq!(
        error_code(&app.gql(title, json!({})).await),
        "GRAPHQL_VALIDATION_FAILED"
    );
    sql(&app, "UPDATE works SET publication_status = 'archived'").await;
    assert!(calendar(&app, 31).await.is_empty());
}

async fn suggestions(app: &TestApp, s: &Session) -> Vec<Value> {
    data(app.as_user(s, SUGGEST, json!({})).await)["recommendations"]
        .as_array()
        .unwrap()
        .clone()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn suggestions_say_why_and_can_be_turned_off(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    // 501 shares two genres with 502 and one with 503; nothing with 504
    sql(&app, "DELETE FROM work_tags").await;
    sql(&app, "DELETE FROM work_genres").await;
    sql(&app, "INSERT INTO work_genres (work_id, genre_id) SELECT w.id, g.id FROM works w, \
        (SELECT id, row_number() OVER (ORDER BY id) AS n FROM genres) g WHERE (right(w.id::text, 3), g.n) IN \
        (('501', 1), ('501', 2), ('502', 1), ('502', 2), ('503', 2), ('504', 3))").await;
    let s = app.register("ana1").await;
    assert!(suggestions(&app, &s).await.is_empty(), "nothing to go by");
    let anon = data(app.gql(SUGGEST, json!({})).await);
    assert_eq!(anon["recommendations"], json!([]));

    data(
        app.as_user(
            &s,
            "mutation($w: ID!) { addFavorite(workId: $w) { createdAt } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    let list = suggestions(&app, &s).await;
    let ends: Vec<&str> = list
        .iter()
        .map(|r| &r["work"]["id"].as_str().unwrap()[33..])
        .collect();
    assert_eq!(ends, ["502", "503"], "the closest first");
    assert_eq!(
        (&list[0]["because"]["id"], &list[0]["wasRead"]),
        (&json!(WORK), &json!(false))
    );

    // works for adults only come to who already has one
    sql(&app, "UPDATE site_settings SET adult_works = true").await;
    sql(&app, "UPDATE works SET content_rating = 'mature' WHERE id = '0193f000-0000-7000-8000-000000000502'").await;
    assert_eq!(suggestions(&app, &s).await.len(), 1);

    // what was dropped says nothing good
    let set = "mutation($w: ID!) { setLibraryStatus(workId: $w, status: DROPPED) { status } }";
    data(app.as_user(&s, set, json!({ "w": WORK })).await);
    assert!(suggestions(&app, &s).await.is_empty());
    sql(&app, "DELETE FROM library_entries").await;
    assert_eq!(suggestions(&app, &s).await.len(), 1);

    let off = "mutation($e: Boolean!) { setRecommendations(enabled: $e) }";
    assert_eq!(
        error_code(&app.gql(off, json!({ "e": false })).await),
        "UNAUTHENTICATED"
    );
    data(app.as_user(&s, off, json!({ "e": false })).await);
    assert!(suggestions(&app, &s).await.is_empty());
    let me = data(
        app.as_user(&s, "{ me { recommendationsEnabled } }", json!({}))
            .await,
    );
    assert_eq!(me["me"]["recommendationsEnabled"], false);
    data(app.as_user(&s, off, json!({ "e": true })).await);
    assert_eq!(suggestions(&app, &s).await.len(), 1);
}
