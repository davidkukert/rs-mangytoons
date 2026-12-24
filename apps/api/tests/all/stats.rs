//! What is read on the site, in sums by day.

use crate::common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const CH1: &str = "0193f000-0000-7000-8000-000000000601";
const CH2: &str = "0193f000-0000-7000-8000-000000000602";

const STATS: &str = "query($d: Int = 30, $w: ID) { siteStats(days: $d, workId: $w) { \
    days { day reads finishes visitorReads newAccounts subscriptions { sold ended refunded } } \
    works { id title reads finishes } \
    chapters { id workId workTitle displayNumber title reads finishes stopped } } }";
const COUNT: &str =
    "mutation($c: ID!, $f: Boolean = false) { countReading(chapterId: $c, finished: $f) }";
const PROGRESS: &str =
    "mutation($i: ReadingProgressInput!) { updateReadingProgress(input: $i) { applied } }";

async fn sql(app: &TestApp, q: &'static str) {
    sqlx::query(q).execute(&app.pool).await.unwrap();
}

async fn read(app: &TestApp, s: &Session, chapter: &str, page: i32, completed: bool) {
    let i = json!({ "chapterId": chapter, "pageNumber": page, "completed": completed,
        "clientUpdatedAt": chrono::Utc::now().to_rfc3339() });
    data(app.as_user(s, PROGRESS, json!({ "i": i })).await);
}

async fn stats(app: &TestApp, s: &Session, days: i32, work: Option<&str>) -> Value {
    data(app.as_user(s, STATS, json!({ "d": days, "w": work })).await)["siteStats"].clone()
}

/// (reads, finishes, reads of visitors) of a day, counted from today back.
fn day(s: &Value, back: usize) -> (i64, i64, i64) {
    let days = s["days"].as_array().unwrap();
    let d = &days[days.len() - 1 - back];
    let n = |k: &str| d[k].as_i64().unwrap();
    (n("reads"), n("finishes"), n("visitorReads"))
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_person_counts_once_a_day_for_each_chapter(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    sql(&app, "UPDATE chapters SET page_count = 20").await;
    let admin = app.user_with_role("chefe", "admin").await;
    let ana = app.register("ana1").await;

    for page in [1, 2, 3] {
        read(&app, &ana, CH1, page, false).await;
    }
    read(&app, &ana, CH1, 20, true).await;
    read(&app, &ana, CH1, 19, false).await;
    read(&app, &ana, CH1, 20, true).await;
    let s = stats(&app, &admin, 7, None).await;
    assert_eq!(s["days"].as_array().unwrap().len(), 7);
    assert_eq!(day(&s, 0), (1, 1, 0));

    // another day is another read, but it was already finished
    sql(&app, "UPDATE reading_days SET day = day - 2").await;
    sql(&app, "UPDATE reading_history SET last_read_at = last_read_at - interval '2 days', first_read_at = first_read_at - interval '2 days'").await;
    read(&app, &ana, CH1, 5, false).await;
    read(&app, &ana, CH1, 20, true).await;
    let s = stats(&app, &admin, 7, None).await;
    assert_eq!((day(&s, 0), day(&s, 2)), ((1, 0, 0), (1, 1, 0)));
    // the period is respected
    let s = stats(&app, &admin, 2, None).await;
    assert_eq!(s["works"][0]["reads"], 1);

    // leaving takes nothing away, and nothing in the sums says who read
    sql(&app, "DELETE FROM reading_history").await;
    assert_eq!(stats(&app, &admin, 7, None).await["works"][0]["reads"], 2);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn visitors_count_only_in_what_is_open(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let count = |c: &'static str, f: bool| app.gql(COUNT, json!({ "c": c, "f": f }));

    data(count(CH1, false).await);
    data(count(CH1, true).await);
    sql(&app, "UPDATE billing_settings SET sales_enabled = true").await;
    // only for subscribers, a draft, and one that doesn't exist: no error, no sum
    sql(&app, "UPDATE chapters SET free_at = now() + interval '1 day' WHERE id = '0193f000-0000-7000-8000-000000000602'").await;
    data(count(CH2, false).await);
    data(count("0193f000-0000-7000-8000-00000000ffff", false).await);
    // who is signed in is counted with the progress
    data(app.as_user(&admin, COUNT, json!({ "c": CH1 })).await);
    let s = stats(&app, &admin, 7, None).await;
    assert_eq!(day(&s, 0), (1, 1, 1));
    assert_eq!(s["chapters"].as_array().unwrap().len(), 1);

    // 300 an hour from one address, with the 2 above; no error after that
    for _ in 0..320 {
        data(count(CH1, false).await);
    }
    assert_eq!(day(&stats(&app, &admin, 7, None).await, 0).0, 298);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn one_work_shows_every_chapter_and_where_people_stop(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    sql(&app, "UPDATE chapters SET page_count = 20").await;
    let admin = app.user_with_role("chefe", "admin").await;
    let ana = app.register("ana1").await;
    read(&app, &ana, CH1, 20, true).await;
    read(&app, &ana, CH2, 4, false).await;
    sql(
        &app,
        "UPDATE reading_progress SET updated_at = now() - interval '20 days'",
    )
    .await;

    let s = stats(&app, &admin, 30, Some(WORK)).await;
    assert_eq!(s["works"], json!([]));
    assert!(s["days"][0]["newAccounts"].is_null());
    assert!(s["days"][0]["subscriptions"].is_null());
    let c = s["chapters"].as_array().unwrap();
    assert!(c.len() > 2, "the ones without reading too");
    assert_eq!((&c[0]["id"], &c[0]["reads"]), (&json!(CH1), &json!(1)));
    assert_eq!(
        (&c[1]["finishes"], &c[1]["stopped"]),
        (&json!(0), &json!(1))
    );
    assert_eq!((&c[2]["reads"], &c[2]["stopped"]), (&json!(0), &json!(0)));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn accounts_and_subscriptions_by_day(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let reader = app.register("ana1").await;
    assert_eq!(
        error_code(&app.gql(STATS, json!({})).await),
        "UNAUTHENTICATED"
    );
    assert_eq!(
        error_code(&app.as_user(&reader, STATS, json!({})).await),
        "FORBIDDEN"
    );

    // four purchases: one went on, one ended, one was given back, one goes on now
    sql(
        &app,
        "INSERT INTO plans (name, days, price_cents) VALUES ('30 dias', 30, 990)",
    )
    .await;
    sql(
        &app,
        "WITH o AS (INSERT INTO orders (id, user_id, plan_id, plan_name, days, price_cents, status, terms_version, expires_at, paid_at, refunded_at) \
           SELECT gen_random_uuid(), u.id, p.id, 'x', 30, 990, v.status, 'x', now(), now() - v.paid, now() - v.refunded \
           FROM plans p, (VALUES ('ana1', 'paid', interval '40 days', NULL::interval), ('ana1', 'paid', interval '32 days', NULL), \
             ('ana1', 'refunded', interval '1 day', interval '1 hour' * 0)) v(name, status, paid, refunded) \
           JOIN users u ON u.username = v.name \
           RETURNING id, user_id, status, paid_at) \
         INSERT INTO access_periods (user_id, order_id, starts_at, ends_at) \
           SELECT user_id, id, paid_at, CASE WHEN status = 'refunded' THEN now() ELSE paid_at + interval '30 days' END FROM o \
           WHERE status = 'paid'",
    )
    .await;
    let s = stats(&app, &admin, 60, None).await;
    let days = s["days"].as_array().unwrap();
    let sum = |k: &str| -> i64 {
        days.iter()
            .map(|d| d["subscriptions"][k].as_i64().unwrap())
            .sum()
    };
    assert_eq!((sum("sold"), sum("ended"), sum("refunded")), (3, 1, 1));
    // the first ended while the second was going on: only the second counts
    assert_eq!(days[59 - 2]["subscriptions"]["ended"], 1);
    assert_eq!(days[59]["newAccounts"], 2);

    // without `billing.manage`, sales stay out
    sql(
        &app,
        "INSERT INTO role_permissions SELECT id, 'stats.view' FROM roles WHERE key = 'moderator'",
    )
    .await;
    let moderator = app.user_with_role("moder1", "moderator").await;
    let s = stats(&app, &moderator, 7, None).await;
    assert!(s["days"][6]["subscriptions"].is_null());
    assert_eq!(s["days"][6]["newAccounts"], 3);
}
