//! Choices that hold for the whole site: works for adults.

use crate::common::{data, error_code, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

/// Seeded published work, in the featured ones or not.
const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const CH1: &str = "0193f000-0000-7000-8000-000000000601";
const SET: &str = "mutation($e: Boolean!, $r: Boolean = false) { setAdultWorks(enabled: $e, takesResponsibility: $r) { adultWorks offAir } }";
const RATE: &str = "mutation($id: ID!, $r: ContentRating!) { updateWork(id: $id, input: { contentRating: $r }) { offAir publicationStatus } }";

/// Every way a reader could reach the work, as (name, is it there).
async fn reach(app: &TestApp, s: &Session) -> Vec<(&'static str, bool)> {
    let d = data(
        app.as_user(
            s,
            &format!(
                "{{ work(id: \"{WORK}\") {{ id }} chapter(id: \"{CH1}\") {{ id }} \
                   works(first: 50) {{ nodes {{ id }} }} found: works(filter: {{ search: \"lua\", publicationStatuses: [PUBLISHED] }}) {{ nodes {{ id }} }} \
                   myFavorites {{ nodes {{ work {{ id }} }} }} featuredWorks {{ id }} recommendedWorks(limit: 50) {{ id }} \
                   myReadingHistory {{ nodes {{ chapter {{ id }} }} }} continueReading {{ chapter {{ id }} }} }}"
            ),
            json!({}),
        )
        .await,
    );
    let has = |v: &Value, id: &str| v.to_string().contains(id);
    vec![
        ("work", has(&d["work"], WORK)),
        ("chapter", has(&d["chapter"], CH1)),
        ("list", has(&d["works"], WORK)),
        ("search", has(&d["found"], WORK)),
        ("favorites", has(&d["myFavorites"], WORK)),
        ("featured", has(&d["featuredWorks"], WORK)),
        ("history", has(&d["myReadingHistory"], CH1)),
        ("continue", has(&d["continueReading"], CH1)),
    ]
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn works_for_adults_stay_off_the_air_until_released(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let ana = app.register("ana1").await;
    for q in [
        "UPDATE works SET title = 'Lua', search_text = 'lua' WHERE id = '0193f000-0000-7000-8000-000000000501'",
        "UPDATE chapters SET page_count = 5",
        "DELETE FROM featured_works",
        "INSERT INTO featured_works (work_id, position) VALUES ('0193f000-0000-7000-8000-000000000501', 1)",
    ] {
        sqlx::query(q).execute(&app.pool).await.unwrap();
    }
    data(
        app.as_user(
            &ana,
            "mutation($w: ID!) { addFavorite(workId: $w) { createdAt } }",
            json!({ "w": WORK }),
        )
        .await,
    );
    let read = json!({ "i": { "chapterId": CH1, "pageNumber": 1, "clientUpdatedAt": chrono::Utc::now().to_rfc3339() } });
    data(
        app.as_user(
            &ana,
            "mutation($i: ReadingProgressInput!) { updateReadingProgress(input: $i) { applied } }",
            read,
        )
        .await,
    );
    let before = reach(&app, &ana).await;
    assert!(before.iter().all(|(_, there)| *there), "{before:?}");

    // it goes off the air by itself, still marked as published
    let d = data(
        app.as_user(&editor, RATE, json!({ "id": WORK, "r": "MATURE" }))
            .await,
    );
    assert_eq!(
        d["updateWork"],
        json!({ "offAir": true, "publicationStatus": "PUBLISHED" })
    );
    let gone = reach(&app, &ana).await;
    assert!(gone.iter().all(|(_, there)| !*there), "{gone:?}");
    // the panel still finds it
    let listed = data(app.as_user(&editor, "{ works(filter: { publicationStatuses: [PUBLISHED] }, first: 50) { nodes { id offAir } } }", json!({})).await);
    assert!(listed["works"]["nodes"]
        .to_string()
        .contains("\"offAir\":true"));

    // a draft can't be published
    for (action, code) in [("unpublishWork", ""), ("publishWork", "CONFLICT")] {
        let q = format!("mutation($id: ID!) {{ {action}(id: $id) {{ id }} }}");
        let r = app.as_user(&editor, &q, json!({ "id": WORK })).await;
        if code.is_empty() {
            data(r);
        } else {
            assert_eq!(error_code(&r), code);
        }
    }
    sqlx::query("UPDATE works SET publication_status = 'published'")
        .execute(&app.pool)
        .await
        .unwrap();

    // only who may, and only who answers for it
    assert_eq!(
        error_code(
            &app.as_user(&editor, SET, json!({ "e": true, "r": true }))
                .await
        ),
        "FORBIDDEN"
    );
    assert_eq!(
        error_code(&app.as_user(&admin, SET, json!({ "e": true })).await),
        "BAD_USER_INPUT"
    );
    let on = data(
        app.as_user(&admin, SET, json!({ "e": true, "r": true }))
            .await,
    );
    assert_eq!(
        on["setAdultWorks"],
        json!({ "adultWorks": true, "offAir": 0 })
    );
    let back = reach(&app, &ana).await;
    assert!(
        back.iter().all(|(_, there)| *there),
        "nothing was lost: {back:?}"
    );

    let off = data(app.as_user(&admin, SET, json!({ "e": false })).await);
    assert_eq!(
        off["setAdultWorks"],
        json!({ "adultWorks": false, "offAir": 1 })
    );
    data(
        app.as_user(&editor, RATE, json!({ "id": WORK, "r": "SAFE" }))
            .await,
    );
    assert!(reach(&app, &ana).await.iter().all(|(_, there)| *there));
    let audited: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'site.adult_works'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(audited, 2);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn old_apps_can_be_asked_to_update(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let q = "mutation($v: String) { setAppMinVersion(version: $v) { appMinVersion } }";
    let public = || app.gql("{ appMinVersion }", json!({}));
    assert_eq!(data(public().await)["appMinVersion"], json!(null));

    let current = env!("CARGO_PKG_VERSION").split('-').next().unwrap();
    for _ in 0..2 {
        data(app.as_user(&admin, q, json!({ "v": current })).await);
    }
    assert_eq!(data(public().await)["appMinVersion"], current);
    // one that doesn't exist would lock everyone out
    for bad in ["999.0.0", "0.7", "0.1.0-rc.1", "texto"] {
        let r = app.as_user(&admin, q, json!({ "v": bad })).await;
        assert_eq!(error_code(&r), "BAD_USER_INPUT", "{bad}");
    }
    assert_eq!(data(public().await)["appMinVersion"], current);
    data(app.as_user(&admin, q, json!({ "v": "" })).await);
    assert_eq!(data(public().await)["appMinVersion"], json!(null));
    let audited: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'site.app_min_version'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(audited, 2);
}
