//! Administration dashboard indicators.

mod common;

use common::{data, error_code, TestApp};
use serde_json::json;
use sqlx::PgPool;

const Q: &str = "query { adminDashboard(days: 7) { totals { worksPublished worksDraft chaptersPublished usersTotal usersNewLast7Days readersActiveLast7Days sessionsActive } activity { day newUsers chaptersPublished activeReaders } topWorks { slug viewCount favorites cover { width } } } }";

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn dashboard_requires_permission_and_reports_totals(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let reader = app.register("reader1").await;
    let moderator = app.user_with_role("moder1", "moderator").await;

    assert_eq!(error_code(&app.gql(Q, json!({})).await), "UNAUTHENTICATED");
    assert_eq!(
        error_code(&app.as_user(&reader, Q, json!({})).await),
        "FORBIDDEN"
    );

    let d = data(app.as_user(&moderator, Q, json!({})).await)["adminDashboard"].clone();
    let t = &d["totals"];
    assert_eq!(t["worksPublished"], 4);
    assert_eq!(t["worksDraft"], 1);
    assert_eq!(t["chaptersPublished"], 12);
    assert_eq!(t["usersTotal"], 2);
    assert_eq!(t["usersNewLast7Days"], 2);
    assert_eq!(t["sessionsActive"], 2);
    let activity = d["activity"].as_array().unwrap();
    assert_eq!(activity.len(), 7);
    assert_eq!(activity[6]["newUsers"], 2, "today is the last day");
    assert_eq!(d["topWorks"].as_array().unwrap().len(), 5);
    // seeded works have no cover in tests: the field is there and null
    assert!(d["topWorks"][0]["cover"].is_null());

    // the panel compares a period with the previous one: up to 180 days
    let d = data(
        app.as_user(
            &moderator,
            "query { adminDashboard(days: 180) { activity { day } } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(
        d["adminDashboard"]["activity"].as_array().unwrap().len(),
        180
    );

    let res = app
        .gql_with(
            "query { adminDashboard(days: 500) { activity { day } } }",
            json!({}),
            Some(&moderator.access),
        )
        .await;
    assert_eq!(error_code(&res), "GRAPHQL_VALIDATION_FAILED");
}
