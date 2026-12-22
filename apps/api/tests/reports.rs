//! Problems reported by readers: sending, the queue and the notice.

mod common;

use common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const REPORT: &str =
    "mutation($i: ReportInput!) { reportProblem(input: $i) { id kind pageNumber details status } }";
const QUEUE: &str = "query($s: ReportStatus!, $f: Int, $a: String) { reportQueue(status: $s, first: $f, after: $a) { totalCount pageInfo { hasNextPage endCursor } nodes { chapterId displayNumber workTitle count reports { id kind pageNumber details } } } }";
const SET: &str =
    "mutation($ids: [ID!]!, $s: ReportStatus!) { setReportStatus(ids: $ids, status: $s) }";
const COUNT: &str = "{ openReportCount }";
const NOTICES: &str =
    "{ unreadNotificationCount myNotifications { nodes { id kind readAt chapter { id } work { id } } } }";

async fn chapters(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("SELECT id::text FROM chapters WHERE work_id = $1::uuid AND publication_status = 'published' ORDER BY position")
        .bind(WORK)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn report(
    app: &TestApp,
    s: &Session,
    chapter: &str,
    kind: &str,
    page: Value,
    details: &str,
) -> Value {
    let i = json!({ "chapterId": chapter, "kind": kind, "pageNumber": page, "details": details });
    app.as_user(s, REPORT, json!({ "i": i })).await
}

async fn queue(app: &TestApp, s: &Session, status: &str) -> Value {
    data(app.as_user(s, QUEUE, json!({ "s": status })).await)["reportQueue"].clone()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn from_the_report_to_the_notice(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let alice = app.register("alice").await;
    let bruno = app.register("bruno").await;
    let editor = app.user_with_role("editora", "editor").await;
    let ch = chapters(&app).await;

    let r = data(report(&app, &alice, &ch[0], "MISSING_PAGE", json!(1), "").await)["reportProblem"]
        .clone();
    // repeating it only updates the details
    let again = data(
        report(
            &app,
            &alice,
            &ch[0],
            "MISSING_PAGE",
            json!(1),
            " falta a luta ",
        )
        .await,
    );
    assert_eq!(again["reportProblem"]["id"], r["id"]);
    assert_eq!(again["reportProblem"]["details"], "falta a luta");
    data(report(&app, &alice, &ch[0], "UNREADABLE", Value::Null, "").await);
    data(report(&app, &bruno, &ch[0], "MISSING_PAGE", json!(1), "").await);
    data(report(&app, &bruno, &ch[1], "WRONG_ORDER", Value::Null, "").await);

    for (kind, page, details) in [
        ("OTHER", Value::Null, " "),
        ("MISSING_PAGE", json!(0), ""),
        ("MISSING_PAGE", json!(9999), ""),
    ] {
        let res = report(&app, &alice, &ch[0], kind, page, details).await;
        assert_eq!(error_code(&res), "BAD_USER_INPUT");
    }

    // grouped by chapter, the latest reported first
    let q = queue(&app, &editor, "OPEN").await;
    assert_eq!(q["totalCount"], 2);
    assert_eq!(q["nodes"][0]["chapterId"], ch[1].as_str());
    assert_eq!(q["nodes"][1]["count"], 3);
    assert_eq!(q["nodes"][1]["reports"].as_array().unwrap().len(), 3);
    assert_eq!(
        data(app.as_user(&editor, COUNT, json!({})).await)["openReportCount"],
        4
    );
    let first = data(
        app.as_user(&editor, QUEUE, json!({ "s": "OPEN", "f": 1 }))
            .await,
    )["reportQueue"]
        .clone();
    assert_eq!(first["pageInfo"]["hasNextPage"], true);
    let next = json!({ "s": "OPEN", "f": 1, "a": first["pageInfo"]["endCursor"] });
    let second = data(app.as_user(&editor, QUEUE, next).await)["reportQueue"].clone();
    assert_eq!(second["nodes"][0]["chapterId"], ch[0].as_str());

    // resolved: each reader gets a notice, once
    let ids: Vec<Value> = q["nodes"][1]["reports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    let set =
        |ids: Value, s: &'static str| app.as_user(&editor, SET, json!({ "ids": ids, "s": s }));
    assert_eq!(
        data(set(json!(ids), "RESOLVED").await)["setReportStatus"],
        3
    );
    assert_eq!(
        data(set(json!(ids), "RESOLVED").await)["setReportStatus"],
        0
    );
    let n = data(app.as_user(&bruno, NOTICES, json!({})).await);
    assert_eq!(n["unreadNotificationCount"], 1);
    assert_eq!(n["myNotifications"]["nodes"][0]["kind"], "REPORT_RESOLVED");
    assert_eq!(
        n["myNotifications"]["nodes"][0]["chapter"]["id"],
        ch[0].as_str()
    );
    let mark = "mutation($ids: [ID!]!) { markNotificationsRead(ids: $ids) }";
    let ids_of_bruno = json!({ "ids": [n["myNotifications"]["nodes"][0]["id"]] });
    assert_eq!(
        data(app.as_user(&alice, mark, ids_of_bruno.clone()).await)["markNotificationsRead"],
        0
    );
    assert_eq!(
        data(app.as_user(&bruno, mark, ids_of_bruno).await)["markNotificationsRead"],
        1
    );
    let all = data(
        app.as_user(&alice, "mutation { markAllNotificationsRead }", json!({}))
            .await,
    );
    assert_eq!(all["markAllNotificationsRead"], 2);

    // rejected: no notice; reopening brings it back to the queue
    let other = queue(&app, &editor, "OPEN").await["nodes"][0]["reports"][0]["id"].clone();
    data(set(json!([other]), "REJECTED").await);
    let n = data(app.as_user(&bruno, NOTICES, json!({})).await);
    assert_eq!(n["unreadNotificationCount"], 0);
    assert_eq!(queue(&app, &editor, "OPEN").await["totalCount"], 0);
    data(set(json!([other]), "OPEN").await);
    assert_eq!(queue(&app, &editor, "OPEN").await["totalCount"], 1);

    // reported again after being resolved: a new report, and the old one can't reopen
    let new = data(report(&app, &alice, &ch[0], "MISSING_PAGE", json!(1), "").await)
        ["reportProblem"]
        .clone();
    assert_ne!(new["id"], r["id"]);
    assert_eq!(error_code(&set(json!([r["id"]]), "OPEN").await), "CONFLICT");

    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE action LIKE 'report.%' ORDER BY created_at, id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        actions,
        ["report.resolved", "report.rejected", "report.reopened"]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn permissions_and_limits(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let reader = app.register("leitora").await;
    let moderator = app.user_with_role("mod", "moderator").await;
    let ch = chapters(&app).await;
    let i = json!({ "i": { "chapterId": ch[0], "kind": "UNREADABLE" } });
    assert_eq!(
        error_code(&app.gql(REPORT, i.clone()).await),
        "UNAUTHENTICATED"
    );
    let r = data(app.as_user(&reader, REPORT, i).await)["reportProblem"]["id"].clone();
    for (q, vars) in [
        (QUEUE, json!({ "s": "OPEN" })),
        (COUNT, json!({})),
        (SET, json!({ "ids": [r], "s": "RESOLVED" })),
    ] {
        assert_eq!(
            error_code(&app.gql(q, vars.clone()).await),
            "UNAUTHENTICATED"
        );
        assert_eq!(
            error_code(&app.as_user(&reader, q, vars.clone()).await),
            "FORBIDDEN"
        );
        data(app.as_user(&moderator, q, vars).await);
    }

    // a chapter readers can't open can't be reported either
    sqlx::query("UPDATE chapters SET publication_status = 'draft' WHERE id = $1::uuid")
        .bind(&ch[1])
        .execute(&app.pool)
        .await
        .unwrap();
    let res = report(&app, &reader, &ch[1], "UNREADABLE", Value::Null, "").await;
    assert_eq!(error_code(&res), "NOT_FOUND");

    for _ in 0..19 {
        data(report(&app, &reader, &ch[0], "UNREADABLE", Value::Null, "").await);
    }
    let res = report(&app, &reader, &ch[0], "UNREADABLE", Value::Null, "").await;
    assert_eq!(error_code(&res), "RATE_LIMITED");
}

/// Twice the same report at once is one; of several people resolving it, one wins.
#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn concurrent_reports_and_resolutions(pool: PgPool) {
    let app = std::sync::Arc::new(TestApp::seeded(pool).await);
    let alice = app.register("alice").await;
    let editor = app.user_with_role("editora", "editor").await;
    let ch = chapters(&app).await[0].clone();
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..12 {
        let (app, alice, ch) = (app.clone(), alice.clone(), ch.clone());
        tasks.spawn(async move {
            data(report(&app, &alice, &ch, "UNREADABLE", Value::Null, "").await)["reportProblem"]
                ["id"]
                .clone()
        });
    }
    let ids = tasks.join_all().await;
    assert!(ids.iter().all(|i| *i == ids[0]));

    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..12 {
        let (app, editor, id) = (app.clone(), editor.clone(), ids[0].clone());
        tasks.spawn(async move {
            data(
                app.as_user(&editor, SET, json!({ "ids": [id], "s": "RESOLVED" }))
                    .await,
            )["setReportStatus"]
                .as_i64()
                .unwrap()
        });
    }
    assert_eq!(tasks.join_all().await.iter().sum::<i64>(), 1);
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'report.resolved'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(n, 1);
}
