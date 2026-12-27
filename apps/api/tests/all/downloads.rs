//! Offline reading: only for subscribers, only where the work allows it.

use crate::common::{data, error_code, Session, TestApp};
use axum::{body::Body, http::Request};
use infrastructure::storage::ObjectStorage;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

/// Seeded published work.
const WORK: &str = "0193f000-0000-7000-8000-000000000501";

async fn page(app: &TestApp, s: Option<&Session>, chapter: &str, n: i32) -> (u16, usize) {
    fetch(app, s, &format!("/downloads/{chapter}/{n}")).await
}

async fn fetch(app: &TestApp, s: Option<&Session>, path: &str) -> (u16, usize) {
    let mut req = Request::get(path);
    if let Some(s) = s {
        req = req.header("authorization", format!("Bearer {}", s.access));
    }
    let res = app
        .router
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status().as_u16();
    if status == 200 {
        assert!(res.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("image/"));
        assert_eq!(res.headers()["cache-control"], "no-store");
    }
    let bytes = axum::body::to_bytes(res.into_body(), 10 << 20)
        .await
        .unwrap();
    (status, bytes.len())
}

async fn check(app: &TestApp, s: &Session, ids: &[&str]) -> Value {
    let q = "query($ids: [ID!]!) { checkDownloads(chapterIds: $ids) { accessUntil allowed } }";
    data(app.as_user(s, q, json!({ "ids": ids })).await)["checkDownloads"].clone()
}

async fn can(app: &TestApp, s: &Session) -> bool {
    let q = "query($w: ID!) { canDownload(workId: $w) }";
    data(app.as_user(s, q, json!({ "w": WORK })).await)["canDownload"] == true
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_subscribers_and_only_where_allowed(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let ana = app.register("ana").await;
    let editor = app.user_with_role("edita", "editor").await;
    let chapter: String = sqlx::query_scalar(
        "SELECT id::text FROM chapters WHERE work_id = $1::uuid AND publication_status = 'published' LIMIT 1",
    )
    .bind(WORK)
    .fetch_one(&pool)
    .await
    .unwrap();

    let q = "mutation($c: ID!, $f: [Upload!]!) { uploadPages(chapterId: $c, files: $f) { id } }";
    let file = (
        "variables.f.0".into(),
        "1.png".into(),
        crate::common::png(40, 60),
    );
    let vars = json!({ "c": chapter, "f": [null] });
    let (_, res) = app.upload(Some(&editor.access), q, vars, vec![file]).await;
    data(res);

    // not subscribed, not even who works in the panel
    assert_eq!(page(&app, None, &chapter, 1).await.0, 401);
    assert_eq!(page(&app, Some(&ana), &chapter, 1).await.0, 403);
    assert_eq!(page(&app, Some(&editor), &chapter, 1).await.0, 403);
    assert!(!can(&app, &ana).await);
    let c = check(&app, &ana, &[&chapter]).await;
    assert!(c["accessUntil"].is_null() && c["allowed"] == json!([]));

    sqlx::query("INSERT INTO access_periods (user_id, starts_at, ends_at) VALUES ($1::uuid, now(), now() + interval '9 days')")
        .bind(&ana.user_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(can(&app, &ana).await);
    let (status, size) = page(&app, Some(&ana), &chapter, 1).await;
    // the file kept, which isn't the one sent
    let kept: i64 = sqlx::query_scalar(
        "SELECT m.byte_size FROM pages p JOIN media m ON m.id = p.media_id \
         WHERE p.chapter_id = $1::uuid AND p.page_number = 1",
    )
    .bind(&chapter)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((status, size as i64), (200, kept));
    assert_eq!(page(&app, Some(&ana), &chapter, 999).await.0, 404);
    let nobody = "0193f000-0000-7000-8000-00000000dead";
    let c = check(&app, &ana, &[&chapter, nobody]).await;
    assert_eq!(c["allowed"], json!([chapter]));

    // a lighter copy, when there is one at least that wide
    let key: String = sqlx::query_scalar(
        "UPDATE media SET variants = jsonb_build_array(jsonb_build_object('width', 20, 'height', 30, \
           'storageKey', 'copy.webp', 'contentType', 'image/webp', 'byteSize', 3)) \
         WHERE kind = 'page' RETURNING variants->0->>'storageKey'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    app.storage
        .put(&key, vec![1, 2, 3], "image/webp")
        .await
        .unwrap();
    let path = |w: i32| format!("/downloads/{chapter}/1?width={w}");
    assert_eq!(fetch(&app, Some(&ana), &path(15)).await, (200, 3));
    assert_eq!(fetch(&app, Some(&ana), &path(30)).await, (200, size));
    assert_eq!(fetch(&app, None, &path(15)).await.0, 401);

    // the panel forbids it in the work, and it is audited once
    let q = "mutation($w: ID!) { setDownloadsAllowed(workId: $w, allowed: false) }";
    for _ in 0..2 {
        data(app.as_user(&editor, q, json!({ "w": WORK })).await);
    }
    assert_eq!(
        error_code(&app.as_user(&ana, q, json!({ "w": WORK })).await),
        "FORBIDDEN"
    );
    assert!(!can(&app, &ana).await);
    assert_eq!(page(&app, Some(&ana), &chapter, 1).await.0, 404);
    assert_eq!(check(&app, &ana, &[&chapter]).await["allowed"], json!([]));
    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_logs WHERE action = 'work.downloads_changed'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audits, 1);

    // allowed again, but the chapter is a draft now
    sqlx::query("UPDATE works SET downloads_allowed = true")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE chapters SET publication_status = 'draft' WHERE id = $1::uuid")
        .bind(&chapter)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(page(&app, Some(&ana), &chapter, 1).await.0, 404);
    assert_eq!(check(&app, &ana, &[&chapter]).await["allowed"], json!([]));
}
