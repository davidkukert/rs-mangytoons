//! Scheduled publication of chapters.

mod common;

use application::content::ScheduledRun;
use common::{data, error_code, png, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

/// Seeded published work with 3 published chapters.
const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const SCHEDULE: &str = "mutation($id: ID!, $at: DateTime!) { scheduleChapter(id: $id, at: $at) { publicationStatus publishedAt scheduledAt } }";

/// A draft with `pages` pages.
async fn draft(app: &TestApp, s: &Session, number: f64, pages: usize) -> String {
    let d = data(
        app.as_user(
            s,
            "mutation($w: ID!, $i: ChapterInputGql!) { createChapter(workId: $w, input: $i) { id } }",
            json!({ "w": WORK, "i": { "number": number, "title": "Futuro" } }),
        )
        .await,
    );
    let id = d["createChapter"]["id"].as_str().unwrap().to_string();
    if pages > 0 {
        let files = (0..pages)
            .map(|i| {
                (
                    format!("variables.files.{i}"),
                    format!("{i}.png"),
                    png(40, 60),
                )
            })
            .collect();
        let (_, res) = app
            .upload(
                Some(&s.access),
                "mutation($c: ID!, $files: [Upload!]!) { uploadPages(chapterId: $c, files: $files) { id } }",
                json!({ "c": id, "files": vec![Value::Null; pages] }),
                files,
            )
            .await;
        data(res);
    }
    id
}

fn in_hours(h: i64) -> String {
    (chrono::Utc::now() + chrono::Duration::hours(h)).to_rfc3339()
}

async fn schedule(app: &TestApp, s: &Session, id: &str) -> Value {
    data(
        app.as_user(s, SCHEDULE, json!({ "id": id, "at": in_hours(2) }))
            .await,
    )["scheduleChapter"]
        .clone()
}

/// Moves the scheduled time to the past.
async fn make_due(app: &TestApp, id: &str) {
    sqlx::query(
        "UPDATE chapters SET scheduled_at = now() - interval '1 minute' WHERE id = $1::uuid",
    )
    .bind(id)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn act(app: &TestApp, s: &Session, mutation: &str, id: &str) -> Value {
    app.as_user(
        s,
        &format!(
            "mutation($id: ID!) {{ {mutation}(id: $id) {{ publicationStatus scheduledAt }} }}"
        ),
        json!({ "id": id }),
    )
    .await
}

/// Everything an anonymous reader can use to notice a chapter.
async fn publicly_visible(app: &TestApp, id: &str, number: f64) -> bool {
    let d = data(
        app.gql(
            "query($w: ID!, $id: ID!) { chapter(id: $id) { id } work(id: $w) { chapterCount latestChapter { number } chapters(first: 50) { nodes { id next { id } } } } }",
            json!({ "w": WORK, "id": id }),
        )
        .await,
    );
    let direct = !d["chapter"].is_null();
    let listed = d["work"]["chapters"].to_string().contains(id);
    let latest = d["work"]["latestChapter"]["number"] == number;
    assert!(
        direct == listed && listed == latest,
        "inconsistent visibility: {d}"
    );
    direct
}

async fn audit(app: &TestApp, id: &str) -> Vec<(String, bool)> {
    sqlx::query_as(
        "SELECT action, actor_id IS NOT NULL FROM audit_logs WHERE entity_id = $1::uuid \
         AND action <> 'chapter.created' AND action <> 'chapter.pages_added' ORDER BY created_at, id",
    )
    .bind(id)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

fn run(published: u64, failed: u64) -> ScheduledRun {
    ScheduledRun { published, failed }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn scheduled_chapter_is_hidden_until_its_time(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = draft(&app, &editor, 4.0, 1).await;

    let ch = schedule(&app, &editor, &id).await;
    assert_eq!(ch["publicationStatus"], "DRAFT");
    assert!(ch["scheduledAt"].is_string());
    assert!(ch["publishedAt"].is_null());

    // too early: nothing happens
    assert_eq!(app.app.publish_due_chapters().await.unwrap(), run(0, 0));
    assert!(!publicly_visible(&app, &id, 4.0).await);

    let q = "query { adminDashboard(days: 1) { upcomingChapters { id workId workTitle displayNumber title scheduledAt } } }";
    let d = data(app.as_user(&editor, q, json!({})).await);
    let upcoming = &d["adminDashboard"]["upcomingChapters"];
    assert_eq!(upcoming.as_array().unwrap().len(), 1);
    assert_eq!(upcoming[0]["id"], id);
    assert_eq!(upcoming[0]["workId"], WORK);
    assert_eq!(upcoming[0]["displayNumber"], "4");

    // due but not processed yet: still hidden
    make_due(&app, &id).await;
    assert!(!publicly_visible(&app, &id, 4.0).await);

    assert_eq!(app.app.publish_due_chapters().await.unwrap(), run(1, 0));
    assert!(publicly_visible(&app, &id, 4.0).await);
    assert_eq!(app.app.publish_due_chapters().await.unwrap(), run(0, 0));

    let (cleared, dated, bumped): (bool, bool, bool) = sqlx::query_as(
        "SELECT c.scheduled_at IS NULL, c.published_at IS NOT NULL, w.last_chapter_at = c.published_at \
         FROM chapters c JOIN works w ON w.id = c.work_id WHERE c.id = $1::uuid",
    )
    .bind(&id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert!(cleared && dated && bumped);
    // scheduled by a person, published by the system
    assert_eq!(
        audit(&app, &id).await,
        [
            ("chapter.scheduled".to_string(), true),
            ("chapter.published".to_string(), false)
        ]
    );
    let d = data(app.as_user(&editor, q, json!({})).await);
    assert_eq!(d["adminDashboard"]["upcomingChapters"], json!([]));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn schedule_follows_the_publishing_rules(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;

    let empty = draft(&app, &editor, 4.0, 0).await;
    let res = app
        .as_user(&editor, SCHEDULE, json!({ "id": empty, "at": in_hours(1) }))
        .await;
    assert_eq!(error_code(&res), "CONFLICT", "no pages");

    let id = draft(&app, &editor, 5.0, 1).await;
    let res = app
        .as_user(&editor, SCHEDULE, json!({ "id": id, "at": in_hours(-1) }))
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT", "past date");

    data(act(&app, &editor, "publishChapter", &id).await);
    let res = app
        .as_user(&editor, SCHEDULE, json!({ "id": id, "at": in_hours(1) }))
        .await;
    assert_eq!(error_code(&res), "CONFLICT", "already published");

    let trashed = draft(&app, &editor, 6.0, 1).await;
    data(act(&app, &editor, "deleteChapter", &trashed).await);
    let res = app
        .as_user(
            &editor,
            SCHEDULE,
            json!({ "id": trashed, "at": in_hours(1) }),
        )
        .await;
    assert_eq!(error_code(&res), "CONFLICT", "in the trash");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn schedule_can_be_cancelled(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;

    // explicitly
    let a = draft(&app, &editor, 4.0, 1).await;
    schedule(&app, &editor, &a).await;
    let d = data(act(&app, &editor, "unscheduleChapter", &a).await);
    assert!(d["unscheduleChapter"]["scheduledAt"].is_null());
    data(act(&app, &editor, "unscheduleChapter", &a).await);
    assert_eq!(
        audit(&app, &a).await.len(),
        2,
        "cancelling twice is recorded once"
    );

    // publishing now; taking it down later must not bring the schedule back
    let b = draft(&app, &editor, 5.0, 1).await;
    schedule(&app, &editor, &b).await;
    let d = data(act(&app, &editor, "publishChapter", &b).await);
    assert!(d["publishChapter"]["scheduledAt"].is_null());
    let d = data(act(&app, &editor, "unpublishChapter", &b).await);
    assert!(d["unpublishChapter"]["scheduledAt"].is_null());

    // the trash; restoring does not bring it back either
    let c = draft(&app, &editor, 6.0, 1).await;
    schedule(&app, &editor, &c).await;
    data(act(&app, &editor, "deleteChapter", &c).await);
    let d = data(act(&app, &editor, "restoreChapter", &c).await);
    assert!(d["restoreChapter"]["scheduledAt"].is_null());

    assert_eq!(app.app.publish_due_chapters().await.unwrap(), run(0, 0));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn scheduled_chapter_keeps_at_least_one_page(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = draft(&app, &editor, 4.0, 2).await;
    schedule(&app, &editor, &id).await;
    let d = data(
        app.as_user(
            &editor,
            "query($id: ID!) { chapter(id: $id) { pages { id } } }",
            json!({ "id": id }),
        )
        .await,
    );
    let ids: Vec<&str> = d["chapter"]["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    let q = "mutation($c: ID!, $p: [ID!]!) { deletePages(chapterId: $c, pageIds: $p) { number } }";
    let res = app.as_user(&editor, q, json!({ "c": id, "p": ids })).await;
    assert_eq!(error_code(&res), "CONFLICT");
    let d = data(
        app.as_user(&editor, q, json!({ "c": id, "p": [ids[0]] }))
            .await,
    );
    assert_eq!(d["deletePages"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn concurrent_runs_publish_once(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let mut ids = Vec::new();
    for n in 4..10 {
        let id = draft(&app, &editor, n as f64, 1).await;
        schedule(&app, &editor, &id).await;
        make_due(&app, &id).await;
        ids.push(id);
    }
    let (a, b, c) = tokio::join!(
        app.app.publish_due_chapters(),
        app.app.publish_due_chapters(),
        app.app.publish_due_chapters()
    );
    let runs = [a.unwrap(), b.unwrap(), c.unwrap()];
    assert_eq!(runs.iter().map(|r| r.published).sum::<u64>(), 6, "{runs:?}");
    assert_eq!(runs.iter().map(|r| r.failed).sum::<u64>(), 0, "{runs:?}");
    for id in ids {
        assert_eq!(audit(&app, &id).await.len(), 2);
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn one_bad_chapter_does_not_hold_back_the_others(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let bad = draft(&app, &editor, 4.0, 1).await;
    let busy = draft(&app, &editor, 5.0, 1).await;
    let good = draft(&app, &editor, 6.0, 1).await;
    for id in [&bad, &busy, &good] {
        schedule(&app, &editor, id).await;
        make_due(&app, id).await;
    }
    sqlx::query("UPDATE chapters SET page_count = 0 WHERE id = $1::uuid")
        .bind(&bad)
        .execute(&app.pool)
        .await
        .unwrap();
    // someone else holds this row: skipped now, published on the next run
    let mut tx = app.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM chapters WHERE id = $1::uuid FOR UPDATE")
        .bind(&busy)
        .execute(&mut *tx)
        .await
        .unwrap();

    assert_eq!(app.app.publish_due_chapters().await.unwrap(), run(1, 1));
    assert!(publicly_visible(&app, &good, 6.0).await);
    assert_eq!(
        audit(&app, &bad).await.last().unwrap(),
        &("chapter.schedule_failed".to_string(), false)
    );
    tx.rollback().await.unwrap();
    // the bad one lost its schedule, so it does not fail forever
    assert_eq!(app.app.publish_due_chapters().await.unwrap(), run(1, 0));
}
