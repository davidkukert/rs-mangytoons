//! Texts of the public pages, written in the panel.

use crate::common::{data, error_code, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

const READ: &str = "query($p: SitePage!) { sitePage(page: $p) { body updatedAt } }";
const SAVE: &str =
    "mutation($p: SitePage!, $b: String) { saveSitePage(page: $p, body: $b) { body updatedAt } }";

async fn read(app: &TestApp, page: &str) -> Value {
    data(app.gql(READ, json!({ "p": page })).await)["sitePage"].clone()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn pages_are_written_in_the_panel(pool: PgPool) {
    let app = TestApp::seeded(pool.clone()).await;
    for page in ["ABOUT", "TERMS", "PRIVACY", "COPYRIGHT"] {
        let p = read(&app, page).await;
        assert!(p["body"].as_str().unwrap().len() > 300, "{page}");
        assert_eq!(p["updatedAt"], Value::Null);
    }

    let new = json!({ "p": "TERMS", "b": "  ## Regras\r\nSeja gentil.\n" });
    assert_eq!(
        error_code(&app.gql(SAVE, new.clone()).await),
        "UNAUTHENTICATED"
    );
    let editor = app.user_with_role("edu", "editor").await;
    assert_eq!(
        error_code(&app.as_user(&editor, SAVE, new.clone()).await),
        "FORBIDDEN"
    );
    let admin = app.user_with_role("chefe", "admin").await;
    for bad in [" \n ".to_owned(), "a".repeat(60_001)] {
        let r = app
            .as_user(&admin, SAVE, json!({ "p": "TERMS", "b": bad }))
            .await;
        assert_eq!(error_code(&r), "BAD_USER_INPUT");
    }

    let offer = "{ offer { termsVersion } }";
    let before = data(app.gql(offer, json!({})).await)["offer"]["termsVersion"].clone();
    let about = read(&app, "ABOUT").await;
    // saving the same twice is one version
    for _ in 0..2 {
        data(app.as_user(&admin, SAVE, new.clone()).await);
    }
    let p = read(&app, "TERMS").await;
    assert_eq!(p["body"], "## Regras\nSeja gentil.");
    assert!(p["updatedAt"].is_string());
    assert_eq!(read(&app, "ABOUT").await, about);
    // who buys accepts another version
    let after = data(app.gql(offer, json!({})).await)["offer"]["termsVersion"].clone();
    assert_ne!(before, after);

    // the original comes back, and what was written stays in the history
    for _ in 0..2 {
        data(
            app.as_user(&admin, SAVE, json!({ "p": "TERMS", "b": null }))
                .await,
        );
    }
    assert_eq!(read(&app, "TERMS").await["updatedAt"], Value::Null);
    assert_eq!(
        data(app.gql(offer, json!({})).await)["offer"]["termsVersion"],
        before
    );
    let (versions, audited): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM page_versions), \
         (SELECT count(*) FROM audit_logs WHERE action = 'site.page_changed')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((versions, audited), (2, 2));
}
