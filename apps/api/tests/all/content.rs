//! Volumes, chapters, pages and media uploads.

use crate::common::{data, error_code, png, test_config_with, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

/// Seeded published work "a-lamina-do-crepusculo" with 3 published chapters.
const WORK: &str = "0193f000-0000-7000-8000-000000000501";
/// Seeded draft work.
const DRAFT_WORK: &str = "0193f000-0000-7000-8000-000000000505";

const UPLOAD: &str = "mutation($c: ID!, $files: [Upload!]!) { uploadPages(chapterId: $c, files: $files) { id number image { url width height contentType } } }";

fn files(n: usize) -> Vec<(String, String, Vec<u8>)> {
    (0..n)
        .map(|i| {
            (
                format!("variables.files.{i}"),
                format!("{i:03}.png"),
                png(40 + i as u32, 60),
            )
        })
        .collect()
}

async fn create_chapter(app: &TestApp, s: &Session, work: &str, number: f64) -> String {
    let d = data(
        app.as_user(
            s,
            "mutation($w: ID!, $i: ChapterInputGql!) { createChapter(workId: $w, input: $i) { id position publicationStatus } }",
            json!({ "w": work, "i": { "number": number, "title": "Novo" } }),
        )
        .await,
    );
    assert_eq!(d["createChapter"]["publicationStatus"], "DRAFT");
    d["createChapter"]["id"].as_str().unwrap().to_string()
}

async fn chapter_numbers(app: &TestApp, token: Option<&Session>) -> Vec<f64> {
    let q = "query($w: ID!) { work(id: $w) { chapters(first: 50) { nodes { number } } } }";
    let res = match token {
        Some(s) => app.as_user(s, q, json!({ "w": WORK })).await,
        None => app.gql(q, json!({ "w": WORK })).await,
    };
    data(res)["work"]["chapters"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["number"].as_f64().unwrap())
        .collect()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn editor_uploads_pages_and_publishes_chapter(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = create_chapter(&app, &editor, WORK, 4.0).await;

    // drafts without pages cannot be published
    let res = app
        .as_user(
            &editor,
            "mutation($id: ID!) { publishChapter(id: $id) { id } }",
            json!({ "id": id }),
        )
        .await;
    assert_eq!(error_code(&res), "CONFLICT");

    let (status, res) = app
        .upload(
            Some(&editor.access),
            UPLOAD,
            json!({ "c": id, "files": [null, null, null] }),
            files(3),
        )
        .await;
    assert_eq!(status, 200, "{res}");
    let pages = data(res)["uploadPages"].as_array().unwrap().clone();
    assert_eq!(pages.len(), 3);
    assert_eq!(pages[0]["number"], 1);
    assert_eq!(pages[2]["image"]["width"], 42);
    assert_eq!(pages[0]["image"]["contentType"], "image/webp");
    assert!(pages[0]["image"]["url"]
        .as_str()
        .unwrap()
        .contains("/chapters/"));
    assert_eq!(app.storage.len(), 3);

    // draft is hidden from the public
    assert_eq!(chapter_numbers(&app, None).await, vec![1.0, 2.0, 3.0]);
    let res = app
        .gql(
            "query($id: ID!) { chapter(id: $id) { id } }",
            json!({ "id": id }),
        )
        .await;
    assert!(data(res)["chapter"].is_null());

    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { publishChapter(id: $id) { publishedAt } }",
            json!({ "id": id }),
        )
        .await,
    );
    assert_eq!(chapter_numbers(&app, None).await, vec![1.0, 2.0, 3.0, 4.0]);
    let d = data(
        app.gql(
            "query($id: ID!) { chapter(id: $id) { pageCount pages { number } previous { number } next { id } work { slug latestChapter { number } chapterCount } } }",
            json!({ "id": id }),
        )
        .await,
    );
    let ch = &d["chapter"];
    assert_eq!(ch["pageCount"], 3);
    assert_eq!(ch["previous"]["number"], 3.0);
    assert!(ch["next"].is_null());
    assert_eq!(ch["work"]["latestChapter"]["number"], 4.0);
    assert_eq!(ch["work"]["chapterCount"], 4);

    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE entity_id = $1::uuid ORDER BY created_at, id",
    )
    .bind(&id)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        actions,
        [
            "chapter.created",
            "chapter.pages_added",
            "chapter.published"
        ]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn uploads_are_validated_and_all_or_nothing(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = create_chapter(&app, &editor, WORK, 4.0).await;

    // an SVG/HTML disguised as PNG plus a valid file: nothing is stored
    let mut f = files(1);
    f.push((
        "variables.files.1".into(),
        "evil.png".into(),
        b"<svg onload=alert(1)></svg>".to_vec(),
    ));
    let (_, res) = app
        .upload(
            Some(&editor.access),
            UPLOAD,
            json!({ "c": id, "files": [null, null] }),
            f,
        )
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");
    assert_eq!(
        res["errors"][0]["extensions"]["fields"][0]["field"],
        "files.1"
    );
    assert_eq!(app.storage.len(), 0);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM media")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);

    // file over MEDIA_MAX_FILE_BYTES (200 kB in tests) is rejected by the parser
    let big = vec![(
        "variables.files.0".to_string(),
        "big.png".to_string(),
        vec![0u8; 300_000],
    )];
    let (status, res) = app
        .upload(
            Some(&editor.access),
            UPLOAD,
            json!({ "c": id, "files": [null] }),
            big,
        )
        .await;
    assert_eq!(status, 413, "{res}");
    assert_eq!(error_code(&res), "PAYLOAD_TOO_LARGE");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn an_upload_out_of_time_keeps_nothing_and_one_image_always_goes(pool: PgPool) {
    infrastructure::seed::seed_catalog(&pool).await.unwrap();
    let app = TestApp::with_config(pool, test_config_with(&[("UPLOAD_CONVERT_SECS", "0")])).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = create_chapter(&app, &editor, WORK, 4.0).await;

    let (status, res) = app
        .upload(
            Some(&editor.access),
            UPLOAD,
            json!({ "c": id, "files": [null, null] }),
            files(2),
        )
        .await;
    assert_eq!(status, 200, "{res}");
    assert_eq!(error_code(&res), "UPLOAD_TOO_SLOW");
    assert_eq!(app.storage.len(), 0);

    let (_, res) = app
        .upload(
            Some(&editor.access),
            UPLOAD,
            json!({ "c": id, "files": [null] }),
            files(1),
        )
        .await;
    assert_eq!(data(res)["uploadPages"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn uploads_require_permission(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let reader = app.register("reader1").await;
    let id = create_chapter(&app, &editor, WORK, 4.0).await;

    let (status, res) = app
        .upload(None, UPLOAD, json!({ "c": id, "files": [null] }), files(1))
        .await;
    assert_eq!(status, 403);
    assert_eq!(error_code(&res), "FORBIDDEN");
    let (status, _) = app
        .upload(
            Some(&reader.access),
            UPLOAD,
            json!({ "c": id, "files": [null] }),
            files(1),
        )
        .await;
    assert_eq!(status, 403);

    let res = app
        .as_user(
            &reader,
            "mutation($w: ID!) { createChapter(workId: $w, input: { number: 9 }) { id } }",
            json!({ "w": WORK }),
        )
        .await;
    assert_eq!(error_code(&res), "FORBIDDEN");
    // hidden chapters are only listed for managers
    let res = app
        .as_user(
            &reader,
            "query($w: ID!) { work(id: $w) { chapters(includeHidden: true) { totalCount } } }",
            json!({ "w": WORK }),
        )
        .await;
    assert_eq!(error_code(&res), "FORBIDDEN");
    assert_eq!(app.storage.len(), 0);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn pages_can_be_reordered_and_deleted(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = create_chapter(&app, &editor, WORK, 4.0).await;
    let (_, res) = app
        .upload(
            Some(&editor.access),
            UPLOAD,
            json!({ "c": id, "files": [null, null, null] }),
            files(3),
        )
        .await;
    let ids: Vec<Value> = data(res)["uploadPages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].clone())
        .collect();

    // incomplete order is rejected
    let res = app
        .as_user(
            &editor,
            "mutation($c: ID!, $p: [ID!]!) { reorderPages(chapterId: $c, pageIds: $p) { id } }",
            json!({ "c": id, "p": [ids[0], ids[1]] }),
        )
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");

    let d = data(
        app.as_user(
            &editor,
            "mutation($c: ID!, $p: [ID!]!) { reorderPages(chapterId: $c, pageIds: $p) { id number image { width } } }",
            json!({ "c": id, "p": [ids[2], ids[0], ids[1]] }),
        )
        .await,
    );
    let pages = d["reorderPages"].as_array().unwrap();
    assert_eq!(pages[0]["id"], ids[2]);
    assert_eq!(pages[0]["number"], 1);
    assert_eq!(pages[0]["image"]["width"], 42);

    let d = data(
        app.as_user(
            &editor,
            "mutation($c: ID!, $p: [ID!]!) { deletePages(chapterId: $c, pageIds: $p) { id number } }",
            json!({ "c": id, "p": [ids[0]] }),
        )
        .await,
    );
    let pages = d["deletePages"].as_array().unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[1]["id"], ids[1]);
    assert_eq!(pages[1]["number"], 2);
    let page_count: i32 = sqlx::query_scalar("SELECT page_count FROM chapters WHERE id = $1::uuid")
        .bind(&id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(page_count, 2);
    let deleted: i64 =
        sqlx::query_scalar("SELECT count(*) FROM media WHERE deleted_at IS NOT NULL")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(deleted, 1);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn chapters_reorder_delete_restore_and_conflicts(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;

    // duplicate number in the same language
    let res = app
        .as_user(
            &editor,
            "mutation($w: ID!) { createChapter(workId: $w, input: { number: 2 }) { id } }",
            json!({ "w": WORK }),
        )
        .await;
    assert_eq!(error_code(&res), "CONFLICT");

    let all = data(
        app.as_user(&editor, "query($w: ID!) { work(id: $w) { chapters(includeHidden: true) { nodes { id number } } } }", json!({ "w": WORK }))
            .await,
    );
    let ids: Vec<Value> = all["work"]["chapters"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].clone())
        .collect();

    data(
        app.as_user(
            &editor,
            "mutation($w: ID!, $c: [ID!]!) { reorderChapters(workId: $w, chapterIds: $c) { id position } }",
            json!({ "w": WORK, "c": [ids[2], ids[1], ids[0]] }),
        )
        .await,
    );
    assert_eq!(chapter_numbers(&app, None).await, vec![3.0, 2.0, 1.0]);

    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { deleteChapter(id: $id) { deletedAt } }",
            json!({ "id": ids[0] }),
        )
        .await,
    );
    assert_eq!(chapter_numbers(&app, None).await, vec![3.0, 2.0]);
    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { restoreChapter(id: $id) { deletedAt } }",
            json!({ "id": ids[0] }),
        )
        .await,
    );
    assert_eq!(chapter_numbers(&app, None).await, vec![3.0, 2.0, 1.0]);

    // newest first + pagination
    let d = data(
        app.gql(
            "query($w: ID!) { work(id: $w) { chapters(first: 2, descending: true) { totalCount pageInfo { hasNextPage endCursor } nodes { number } } } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    let c = &d["work"]["chapters"];
    assert_eq!(c["totalCount"], 3);
    assert_eq!(c["nodes"][0]["number"], 1.0);
    assert_eq!(c["pageInfo"]["hasNextPage"], true);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn chapters_of_draft_works_are_hidden(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = create_chapter(&app, &editor, DRAFT_WORK, 1.0).await;
    app.upload(
        Some(&editor.access),
        UPLOAD,
        json!({ "c": id, "files": [null] }),
        files(1),
    )
    .await;
    data(
        app.as_user(
            &editor,
            "mutation($id: ID!) { publishChapter(id: $id) { id } }",
            json!({ "id": id }),
        )
        .await,
    );

    let res = app
        .gql(
            "query($id: ID!) { chapter(id: $id) { id } }",
            json!({ "id": id }),
        )
        .await;
    assert!(data(res)["chapter"].is_null());
    let res = app
        .as_user(
            &editor,
            "query($id: ID!) { chapter(id: $id) { pages { number } } }",
            json!({ "id": id }),
        )
        .await;
    assert_eq!(data(res)["chapter"]["pages"][0]["number"], 1);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn volumes_and_covers(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let v = data(
        app.as_user(
            &editor,
            "mutation($w: ID!) { createVolume(workId: $w, input: { number: 1, title: \"Início\" }) { id number } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    let vid = v["createVolume"]["id"].clone();
    let res = app
        .as_user(
            &editor,
            "mutation($w: ID!) { createVolume(workId: $w, input: { number: 1 }) { id } }",
            json!({ "w": WORK }),
        )
        .await;
    assert_eq!(error_code(&res), "CONFLICT");

    let chapter = create_chapter(&app, &editor, WORK, 5.0).await;
    let d = data(
        app.as_user(
            &editor,
            "mutation($id: ID!, $v: ID) { updateChapter(id: $id, input: { volumeId: $v, title: \"Renomeado\" }) { volumeId title } }",
            json!({ "id": chapter, "v": vid }),
        )
        .await,
    );
    assert_eq!(d["updateChapter"]["volumeId"], vid);
    assert_eq!(d["updateChapter"]["title"], "Renomeado");

    let q = "mutation($w: ID!, $f: Upload!) { setWorkCover(workId: $w, file: $f) { cover { width height url variants { width height url } } } }";
    let f = vec![(
        "variables.f".to_string(),
        "cover.png".to_string(),
        png(36, 54),
    )];
    let (_, res) = app
        .upload(Some(&editor.access), q, json!({ "w": WORK, "f": null }), f)
        .await;
    let cover = data(res)["setWorkCover"]["cover"].clone();
    assert_eq!(cover["width"], 36);
    assert!(cover["url"].as_str().unwrap().contains("/cover/"));
    // too narrow for copies
    assert_eq!(cover["variants"], json!([]));

    // replacing the cover soft-deletes the previous one
    let f = vec![(
        "variables.f".to_string(),
        "cover2.png".to_string(),
        png(40, 60),
    )];
    app.upload(Some(&editor.access), q, json!({ "w": WORK, "f": null }), f)
        .await;
    let deleted: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM media WHERE kind = 'cover' AND deleted_at IS NOT NULL",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(deleted, 1);
    let d = data(
        app.gql(
            "query($w: ID!) { work(id: $w) { cover { width } volumes { title } } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    assert_eq!(d["work"]["cover"]["width"], 40);
    assert_eq!(d["work"]["volumes"][0]["title"], "Início");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn covers_get_resized_copies_that_gc_removes(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let q = "mutation($w: ID!, $f: Upload!) { setWorkCover(workId: $w, file: $f) { cover { width url variants { width height url } } } }";
    let upload = |name: &str, w, h| vec![("variables.f".to_string(), name.to_string(), png(w, h))];
    let (_, res) = app
        .upload(
            Some(&editor.access),
            q,
            json!({ "w": WORK, "f": null }),
            upload("big.png", 400, 600),
        )
        .await;
    let cover = data(res)["setWorkCover"]["cover"].clone();
    let sizes: Vec<(i64, i64)> = cover["variants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (v["width"].as_i64().unwrap(), v["height"].as_i64().unwrap()))
        .collect();
    assert_eq!(sizes, vec![(160, 240), (320, 480)]);
    assert!(cover["variants"][0]["url"]
        .as_str()
        .unwrap()
        .ends_with("-w160.jpg?expires_in=3600"));
    assert_eq!(app.storage.len(), 3);

    // the public query exposes the same copies
    let d = data(
        app.gql(
            "query($w: ID!) { work(id: $w) { cover { variants { width } } } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    assert_eq!(d["work"]["cover"]["variants"][1]["width"], 320);

    // replacing the cover; once the old one is collected, its copies go too
    app.upload(
        Some(&editor.access),
        q,
        json!({ "w": WORK, "f": null }),
        upload("next.png", 200, 300),
    )
    .await;
    assert_eq!(app.storage.len(), 3 + 2);
    sqlx::query(
        "UPDATE media SET deleted_at = now() - interval '30 days' WHERE deleted_at IS NOT NULL",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(app.app.collect_media_garbage(7).await.unwrap(), 1);
    assert_eq!(app.storage.len(), 2);

    // covers stored before copies existed are filled in by `media-variants`
    sqlx::query("UPDATE media SET variants = '[]'::jsonb")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(app.app.backfill_cover_variants().await.unwrap(), 1);
    assert_eq!(app.app.backfill_cover_variants().await.unwrap(), 0);
    assert_eq!(app.storage.len(), 2);
}

/// Heavy enough as PNG for the copies to be worth it.
fn noisy_page() -> Vec<u8> {
    infrastructure::images::encode_png(800, 100, |x, y| {
        let n = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) >> 7;
        [n as u8, (n >> 8) as u8, (n >> 16) as u8]
    })
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn pages_get_lighter_copies_after_the_upload(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = create_chapter(&app, &editor, WORK, 4.0).await;
    let q = "mutation($c: ID!, $files: [Upload!]!) { uploadPages(chapterId: $c, files: $files) { id image { variants { width } } } }";
    let file = |i: usize, bytes| (format!("variables.files.{i}"), format!("{i}.png"), bytes);
    let (_, res) = app
        .upload(
            Some(&editor.access),
            q,
            json!({ "c": id, "files": [null, null] }),
            vec![file(0, noisy_page()), file(1, png(40, 60))],
        )
        .await;
    // the upload doesn't wait for them
    let pages = data(res)["uploadPages"].clone();
    assert_eq!(pages[0]["image"]["variants"], json!([]));
    assert_eq!(app.storage.len(), 2);

    assert!(app.app.make_waiting_copies().await.unwrap());
    assert!(app.app.make_waiting_copies().await.unwrap());
    assert!(!app.app.make_waiting_copies().await.unwrap());
    assert_eq!(app.storage.len(), 3);
    let read = "query($c: ID!) { chapter(id: $c) { pages { image { width variants { width height url } } } } }";
    let d = data(app.as_user(&editor, read, json!({ "c": id })).await);
    let image = &d["chapter"]["pages"][0]["image"];
    assert_eq!(image["width"], 800);
    assert_eq!(image["variants"][0]["width"], 720);
    assert_eq!(image["variants"][0]["height"], 90);
    assert!(image["variants"][0]["url"]
        .as_str()
        .unwrap()
        .contains("-w720.webp"));
    assert_eq!(d["chapter"]["pages"][1]["image"]["variants"], json!([]));

    // older pages: `media-variants`, which doesn't repeat what is done
    assert_eq!(app.app.backfill_page_copies().await.unwrap(), 0);
    sqlx::query("UPDATE media SET variants = '[]'::jsonb, copies_state = 'none'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(app.app.backfill_page_copies().await.unwrap(), 1);
    assert_eq!(app.app.backfill_page_copies().await.unwrap(), 0);
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM media WHERE kind = 'page' AND copies_state <> 'done'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(left, 0);

    // a page removed takes its copies along
    let q = "mutation($c: ID!, $p: [ID!]!) { deletePages(chapterId: $c, pageIds: $p) { id } }";
    data(
        app.as_user(&editor, q, json!({ "c": id, "p": [pages[0]["id"]] }))
            .await,
    );
    sqlx::query(
        "UPDATE media SET deleted_at = now() - interval '30 days' WHERE deleted_at IS NOT NULL",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(app.app.collect_media_garbage(7).await.unwrap(), 1);
    assert_eq!(app.storage.len(), 1);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn repeated_uploads_do_not_duplicate_pages(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let id = create_chapter(&app, &editor, WORK, 4.0).await;
    let q = "mutation($c: ID!, $files: [Upload!]!, $n: Int) { uploadPages(chapterId: $c, files: $files, expectedPageCount: $n) { number } }";
    let send = |n: i32| {
        app.upload(
            Some(&editor.access),
            q,
            json!({ "c": id, "files": [null, null], "n": n }),
            files(2),
        )
    };
    assert_eq!(
        data(send(0).await.1)["uploadPages"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let stored = app.storage.len();
    assert_eq!(error_code(&send(0).await.1), "CONFLICT", "sent again");
    assert_eq!(
        app.storage.len(),
        stored,
        "nothing left behind in the storage"
    );
    assert_eq!(
        data(send(2).await.1)["uploadPages"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    // the original and its repetition racing each other: exactly one wins
    let (a, b, c) = tokio::join!(send(4), send(4), send(4));
    let ok = [&a, &b, &c]
        .iter()
        .filter(|r| r.1.get("errors").is_none())
        .count();
    assert_eq!(ok, 1, "{a:?} {b:?} {c:?}");
    assert_eq!(app.storage.len(), 6);
}
