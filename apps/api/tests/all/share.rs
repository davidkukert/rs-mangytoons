//! What search engines and previews of links get.

use axum::{body::Body, http::Request};
use serde_json::json;
use sqlx::PgPool;
use tower::ServiceExt;

use crate::common::{data, error_code, png, TestApp};

async fn get(app: &TestApp, path: &str) -> (u16, String, Vec<u8>) {
    let req = Request::get(path).body(Body::empty()).unwrap();
    let res = app.router.clone().oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let kind = res
        .headers()
        .get("content-type")
        .map_or("", |v| v.to_str().unwrap())
        .to_owned();
    let bytes = axum::body::to_bytes(res.into_body(), 10 << 20)
        .await
        .unwrap();
    (status, kind, bytes.to_vec())
}
async fn text(app: &TestApp, path: &str) -> String {
    let (status, _, bytes) = get(app, path).await;
    assert_eq!(status, 200, "{path}");
    String::from_utf8(bytes).unwrap()
}
async fn head(app: &TestApp, path: &str) -> String {
    text(app, &format!("/share/head?path={path}")).await
}

const SLUG: &str = "cafe-na-lua";

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_work_is_described_and_escaped(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let editor = app.user_with_role("edita", "editor").await;
    let id: String = sqlx::query_scalar("SELECT id::text FROM works WHERE slug = $1")
        .bind(SLUG)
        .fetch_one(&pool)
        .await
        .unwrap();
    let path = format!("/obras/{SLUG}");

    let q = "mutation($w: ID!, $f: Upload!) { setWorkCover(workId: $w, file: $f) { id } }";
    let file = (
        "variables.f".to_string(),
        "c.png".to_string(),
        png(700, 1000),
    );
    data(
        app.upload(
            Some(&editor.access),
            q,
            json!({ "w": id, "f": null }),
            vec![file],
        )
        .await
        .1,
    );
    let page = head(&app, &path).await;
    for part in [
        "<title>Café na Lua — Mangytoons</title>",
        "property=\"og:url\" content=\"http://localhost:3000/obras/cafe-na-lua\"",
        "\"@type\":\"ComicSeries\"",
    ] {
        assert!(page.contains(part), "{part} in {page}");
    }
    assert!(!page.contains("noindex"));

    // the cover has an address that doesn't expire, and a light copy
    let i = page.find("/share/covers/").unwrap();
    let cover = page[i..].split('"').next().unwrap().to_owned();
    let (status, kind, bytes) = get(&app, &cover).await;
    assert_eq!((status, kind.as_str()), (200, "image/jpeg"));
    assert_eq!(imagesize(&bytes), 640);

    // written by hand, with characters that would leave the tag
    let edit = "mutation($id: ID!, $i: UpdateWorkInput!) { updateWork(id: $id, input: $i) { shareTitle shareDescription } }";
    let evil = "</title><script>\"x\"</script>";
    let r = data(app.as_user(&editor, edit, json!({ "id": id, "i": { "shareTitle": evil, "shareDescription": " Uma\n frase </script><b> " } })).await);
    assert_eq!(
        r["updateWork"]["shareDescription"],
        "Uma frase </script><b>"
    );
    let page = head(&app, &path).await;
    assert!(page.contains("&lt;/title&gt;&lt;script&gt;&quot;x&quot;"));
    assert_eq!(page.matches("<script").count(), 1, "{page}");
    assert_eq!(page.matches("</script>").count(), 1);
    let r = app
        .as_user(
            &editor,
            edit,
            json!({ "id": id, "i": { "shareTitle": "x".repeat(101) } }),
        )
        .await;
    assert_eq!(error_code(&r), "GRAPHQL_VALIDATION_FAILED");

    // a synopsis in another language isn't shown
    sqlx::query("UPDATE works SET share_description = '', synopsis = 'A moon.', synopsis_untranslated = true").execute(&pool).await.unwrap();
    assert!(head(&app, &path)
        .await
        .contains("Leia Café na Lua no Mangytoons."));

    // for adults: no picture, no synopsis, not in search engines
    sqlx::query("UPDATE site_settings SET adult_works = true")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE works SET content_rating = 'mature', synopsis = 'segredo', synopsis_untranslated = false").execute(&pool).await.unwrap();
    let page = head(&app, &path).await;
    assert!(
        page.contains("noindex") && !page.contains("segredo") && !page.contains("/share/covers/")
    );
    assert_eq!(get(&app, &cover).await.0, 404);
    assert!(!text(&app, "/share/sitemap.xml").await.contains("/obras/"));

    // not public: like a page that doesn't exist
    sqlx::query("UPDATE works SET publication_status = 'draft'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(head(&app, &path).await, head(&app, "/obras/nada").await);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn only_public_pages_are_listed(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    let ana = app.register("ana").await;
    let map = text(&app, "/share/sitemap.xml").await;
    assert!(map.contains("<loc>http://localhost:3000/obras/cafe-na-lua</loc><lastmod>"));
    let drafts: Vec<String> =
        sqlx::query_scalar("SELECT slug FROM works WHERE publication_status <> 'published'")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(
        !drafts.is_empty()
            && drafts
                .iter()
                .all(|d| !map.contains(&format!("/obras/{d}<")))
    );

    for path in [
        "/",
        "/catalogo",
        "/calendario",
        "/colecoes/",
        "/sobre",
        "/termos",
        "/privacidade",
        "/direitos-autorais",
    ] {
        assert!(!head(&app, path).await.contains("noindex"), "{path}");
    }
    for path in [
        "/entrar",
        "/perfil",
        "/pessoas/ana",
        "/ler/x",
        "/listas/%27",
        "/nada/aqui",
        "",
    ] {
        assert_eq!(
            head(&app, path).await.contains("noindex"),
            !path.is_empty(),
            "{path}"
        );
    }

    // chapters have a preview, but stay out of search engines
    let chapter = |status: &'static str| {
        sqlx::query_scalar::<_, String>("SELECT c.id::text FROM chapters c JOIN works w ON w.id = c.work_id WHERE w.publication_status = 'published' AND c.publication_status = $1 LIMIT 1")
            .bind(status)
    };
    let id = chapter("published").fetch_one(&pool).await.unwrap();
    let page = head(&app, &format!("/ler/{id}")).await;
    assert!(
        page.contains("<title>Capítulo ")
            && page.contains("noindex")
            && page.contains("rel=\"canonical\"")
    );
    sqlx::query("UPDATE chapters SET publication_status = 'draft' WHERE id = $1::uuid")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(!head(&app, &format!("/ler/{id}")).await.contains("Capítulo"));

    // a list, only while it is public
    let r = data(
        app.as_user(
            &ana,
            "mutation { saveList(title: \"Para chorar\") { id } }",
            json!({}),
        )
        .await,
    );
    let list = r["saveList"]["id"].as_str().unwrap().to_owned();
    let path = format!("/listas/{list}");
    assert!(!head(&app, &path).await.contains("Para chorar"));
    sqlx::query("UPDATE reading_lists SET is_public = true")
        .execute(&pool)
        .await
        .unwrap();
    let page = head(&app, &path).await;
    assert!(page.contains("Para chorar") && page.contains("noindex") && !page.contains("ana"));

    assert!(text(&app, "/share/robots.txt")
        .await
        .contains("Disallow: /\n"));
}

fn imagesize(jpeg: &[u8]) -> u32 {
    infrastructure::images::inspect(jpeg, 10 << 20)
        .unwrap()
        .width
}
