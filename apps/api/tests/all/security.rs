//! Security hardening: authorization of every administrative operation,
//! global rate limiting, response headers, metrics access and caching.

use crate::common::{data, error_code, test_config_with, TestApp};
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

const NIL: &str = "00000000-0000-7000-8000-000000000000";
const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const CHAPTER: &str = "0193f000-0000-7000-8000-000000000601";

/// Every administrative query and mutation, with arguments that would be
/// valid for an authorized caller. Authorization must be checked before any
/// lookup or validation (no existence or validation leaks).
fn admin_operations() -> Vec<String> {
    let w = WORK;
    let c = CHAPTER;
    let n = NIL;
    let work_input = r#"{ title: "Obra", type: MANGA }"#;
    [
        // queries
        "query { users { totalCount } }".to_string(),
        format!("query {{ user(id: \"{n}\") {{ id }} }}"),
        "query { roles { id } }".into(),
        "query { permissions { key } }".into(),
        "query { auditLogs { totalCount } }".into(),
        "query { adminDashboard { totals { pages } } }".into(),
        "query { works(filter: { publicationStatuses: [DRAFT] }) { totalCount } }".into(),
        "query { works(filter: { onlyDeleted: true }) { totalCount } }".into(),
        "query { creators(includeDeleted: true) { totalCount } }".into(),
        "query { genres(includeDeleted: true) { id } }".into(),
        "query { deliveryOverview { pushAvailable } }".into(),
        "query { deliveryProblems { totalCount } }".into(),
        "query { billingSettings { salesEnabled } }".into(),
        "query { plans { id } }".into(),
        "query { billingTotals { sales } }".into(),
        "query { sales { totalCount } }".into(),
        "query { courtesies { id } }".into(),
        format!("query {{ paidChapters(workId: \"{w}\") {{ days }} }}"),
        "query { coinPackages { id } }".into(),
        "query { readerCoins(username: \"x\") { balance { total } } }".into(),
        "query { mostOpenedChapters { times } }".into(),
        format!("query {{ downloadsAllowed(workId: \"{w}\") }}"),
        format!("mutation {{ setDownloadsAllowed(workId: \"{w}\", allowed: false) }}"),
        // deliveries and paid access
        format!("mutation {{ retryDelivery(id: \"{n}\") }}"),
        "mutation { sendTestEmail }".into(),
        "mutation { saveBillingSettings(input: { salesEnabled: true, sellerName: \"x\", sellerDocument: \"x\", sellerAddress: \"x\", sellerEmail: \"x\" }) { salesEnabled } }".into(),
        "mutation { savePlan(input: { name: \"x\", days: 1, priceCents: 100, isActive: true }) { id } }".into(),
        format!("mutation {{ refundOrder(id: \"{n}\", reason: \"x\") {{ id }} }}"),
        "mutation { grantCourtesy(username: \"leitora\", days: 1, note: \"\") }".into(),
        format!("mutation {{ endCourtesy(id: \"{n}\") }}"),
        format!("mutation {{ setPaidChapters(workId: \"{w}\", input: {{ days: 7, authorized: true }}) }}"),
        format!("mutation {{ holdChapters(workId: \"{w}\", chapterIds: [\"{w}\"]) }}"),
        "mutation { saveCoinPackage(input: { name: \"x\", coins: 1, priceCents: 100, isActive: true }) { id } }".into(),
        "mutation { adjustCoins(username: \"x\", coins: 1, note: \"x\") { total } }".into(),
        format!("mutation {{ freeChapter(id: \"{c}\") }}"),
        // users and roles
        format!("mutation {{ updateUserStatus(userId: \"{n}\", status: SUSPENDED) {{ id }} }}"),
        format!("mutation {{ revokeUserSessions(userId: \"{n}\") }}"),
        format!("mutation {{ resetUserTwoFactor(userId: \"{n}\") }}"),
        "query { siteSettings { adultWorks } }".into(),
        "mutation { setAdultWorks(enabled: true) { adultWorks } }".into(),
        "mutation { setAppMinVersion(version: \"0.1.0\") { appMinVersion } }".into(),
        "mutation { setTwoFactorForStaff(enabled: true) { twoFactorForStaff } }".into(),
        format!("mutation {{ assignRole(userId: \"{n}\", role: \"editor\") {{ id }} }}"),
        format!("mutation {{ removeRole(userId: \"{n}\", role: \"editor\") {{ id }} }}"),
        r#"mutation { createRole(key: "revisor", input: { name: "Revisor", permissions: [] }) { id } }"#.into(),
        format!("mutation {{ updateRole(id: \"{n}\", input: {{ name: \"X\", permissions: [] }}) {{ id }} }}"),
        format!("mutation {{ deleteRole(id: \"{n}\") }}"),
        // works
        format!("mutation {{ createWork(input: {work_input}) {{ id }} }}"),
        format!("mutation {{ updateWork(id: \"{w}\", input: {{ title: \"X\" }}) {{ id }} }}"),
        format!("mutation {{ publishWork(id: \"{w}\") {{ id }} }}"),
        format!("mutation {{ unpublishWork(id: \"{w}\") {{ id }} }}"),
        format!("mutation {{ archiveWork(id: \"{w}\") {{ id }} }}"),
        format!("mutation {{ deleteWork(id: \"{w}\") {{ id }} }}"),
        format!("mutation {{ restoreWork(id: \"{w}\") {{ id }} }}"),
        format!("mutation {{ purgeWork(id: \"{w}\") }}"),
        format!("mutation {{ bulkWorkAction(ids: [\"{w}\"], action: ARCHIVE) {{ succeeded }} }}"),
        format!("mutation {{ removeWorkCover(workId: \"{w}\") {{ id }} }}"),
        // taxonomies and creators
        r#"mutation { createTerm(kind: TAG, input: { name: "Nova" }) { id } }"#.into(),
        format!("mutation {{ updateTerm(kind: TAG, id: \"{n}\", input: {{ name: \"X\" }}) {{ id }} }}"),
        format!("mutation {{ deleteTerm(kind: TAG, id: \"{n}\") {{ id }} }}"),
        format!("mutation {{ restoreTerm(kind: TAG, id: \"{n}\") {{ id }} }}"),
        r#"mutation { createCreator(input: { name: "Nome" }) { id } }"#.into(),
        format!("mutation {{ updateCreator(id: \"{n}\", input: {{ name: \"X\" }}) {{ id }} }}"),
        format!("mutation {{ deleteCreator(id: \"{n}\") {{ id }} }}"),
        format!("mutation {{ restoreCreator(id: \"{n}\") {{ id }} }}"),
        // volumes, chapters and pages
        format!("mutation {{ createVolume(workId: \"{w}\", input: {{ number: 9 }}) {{ id }} }}"),
        format!("mutation {{ updateVolume(id: \"{n}\", input: {{ title: \"X\" }}) {{ id }} }}"),
        format!("mutation {{ deleteVolume(id: \"{n}\") {{ id }} }}"),
        format!("mutation {{ restoreVolume(id: \"{n}\") {{ id }} }}"),
        format!("mutation {{ createChapter(workId: \"{w}\", input: {{ number: 99 }}) {{ id }} }}"),
        format!("mutation {{ updateChapter(id: \"{c}\", input: {{ title: \"X\" }}) {{ id }} }}"),
        format!("mutation {{ publishChapter(id: \"{c}\") {{ id }} }}"),
        format!("mutation {{ unpublishChapter(id: \"{c}\") {{ id }} }}"),
        format!("mutation {{ scheduleChapter(id: \"{c}\", at: \"2099-01-01T00:00:00Z\") {{ id }} }}"),
        format!("mutation {{ unscheduleChapter(id: \"{c}\") {{ id }} }}"),
        format!("mutation {{ deleteChapter(id: \"{c}\") {{ id }} }}"),
        format!("mutation {{ restoreChapter(id: \"{c}\") {{ id }} }}"),
        format!("mutation {{ reorderChapters(workId: \"{w}\", chapterIds: [\"{c}\"]) {{ id }} }}"),
        format!("mutation {{ reorderPages(chapterId: \"{c}\", pageIds: []) {{ id }} }}"),
        format!("mutation {{ deletePages(chapterId: \"{c}\", pageIds: [\"{n}\"]) {{ id }} }}"),
    ]
    .into_iter()
    .collect()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn every_admin_operation_requires_authorization(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let reader = app.register("leitor1").await;

    let mut problems = Vec::new();
    for op in admin_operations() {
        let anon = app.gql(&op, json!({})).await;
        let code = anon["errors"][0]["extensions"]["code"]
            .as_str()
            .unwrap_or("<none>");
        if code != "UNAUTHENTICATED" {
            problems.push(format!("anonymous got {code}: {op}"));
        }
        let as_reader = app.as_user(&reader, &op, json!({})).await;
        let code = as_reader["errors"][0]["extensions"]["code"]
            .as_str()
            .unwrap_or("<none>");
        if code != "FORBIDDEN" {
            problems.push(format!("reader got {code}: {op}"));
        }
    }
    assert!(
        problems.is_empty(),
        "authorization gaps:\n{}",
        problems.join("\n")
    );

    // nothing was changed by the rejected calls
    let work = data(
        app.gql(
            &format!("query {{ work(id: \"{WORK}\") {{ title publicationStatus }} }}"),
            json!({}),
        )
        .await,
    );
    assert_eq!(work["work"]["publicationStatus"], "PUBLISHED");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn uploads_are_rejected_without_permission(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let reader = app.register("leitor2").await;
    let q = "mutation($c: ID!, $f: [Upload!]!) { uploadPages(chapterId: $c, files: $f) { id } }";
    let (status, res) = app
        .upload(
            Some(&reader.access),
            q,
            json!({ "c": CHAPTER, "f": [null] }),
            vec![(
                "variables.f.0".into(),
                "a.png".into(),
                crate::common::png(32, 32),
            )],
        )
        .await;
    assert_eq!(status, 403);
    assert_eq!(error_code(&res), "FORBIDDEN");
}

async fn raw(app: &TestApp, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, String) {
    let res = app.router.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let body = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (status, headers, String::from_utf8_lossy(&body).into_owned())
}

fn graphql_from(ip: &str, forwarded: &str) -> Request<Body> {
    Request::post("/graphql")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", forwarded)
        .extension(axum::extract::ConnectInfo(
            format!("{ip}:4000")
                .parse::<std::net::SocketAddr>()
                .unwrap(),
        ))
        .body(Body::from(
            json!({ "query": "{ health { status } }" }).to_string(),
        ))
        .unwrap()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn global_rate_limit_is_per_client_ip(pool: PgPool) {
    let config = test_config_with(&[("RATE_LIMIT_PER_MINUTE", "3"), ("TRUST_PROXY", "true")]);
    let app = TestApp::with_config(pool, config).await;

    for _ in 0..3 {
        let (status, _, _) = raw(&app, graphql_from("10.0.0.1", "203.0.113.9")).await;
        assert_eq!(status, StatusCode::OK);
    }
    let (status, headers, body) = raw(&app, graphql_from("10.0.0.1", "203.0.113.9")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(headers.contains_key(header::RETRY_AFTER));
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(error_code(&v), "RATE_LIMITED");

    // a spoofed left-most X-Forwarded-For entry does not reset the budget
    let (status, _, _) = raw(&app, graphql_from("10.0.0.1", "1.2.3.4, 203.0.113.9")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    // another client is unaffected
    let (status, _, _) = raw(&app, graphql_from("10.0.0.1", "203.0.113.10")).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn responses_carry_security_headers(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (status, headers, _) = raw(&app, graphql_from("10.0.0.2", "10.0.0.2")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
    assert_eq!(
        headers[header::CONTENT_SECURITY_POLICY],
        "default-src 'none'; frame-ancestors 'none'"
    );
    assert!(headers.contains_key("x-request-id"));
    assert!(
        !headers.contains_key(header::STRICT_TRANSPORT_SECURITY),
        "HSTS only in production"
    );

    // CORS: only configured origins are echoed back
    let preflight = |origin: &str| {
        Request::builder()
            .method("OPTIONS")
            .uri("/graphql")
            .header(header::ORIGIN, origin)
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
            .body(Body::empty())
            .unwrap()
    };
    let (_, h, _) = raw(&app, preflight("http://localhost:3000")).await;
    assert_eq!(
        h[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "http://localhost:3000"
    );
    let (_, h, _) = raw(&app, preflight("https://evil.example")).await;
    assert!(!h.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn metrics_require_the_configured_token(pool: PgPool) {
    let token = "metrics-token-0123456789";
    let app = TestApp::with_config(pool, test_config_with(&[("METRICS_TOKEN", token)])).await;
    raw(&app, graphql_from("10.0.0.3", "10.0.0.3")).await;

    let get = |auth: Option<&str>| {
        let mut r = Request::get("/metrics");
        if let Some(a) = auth {
            r = r.header(header::AUTHORIZATION, a);
        }
        r.body(Body::empty()).unwrap()
    };
    assert_eq!(raw(&app, get(None)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        raw(&app, get(Some("Bearer wrong-token-0123456789")))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let (status, headers, body) = raw(&app, get(Some(&format!("Bearer {token}")))).await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers[header::CONTENT_TYPE]
        .to_str()
        .unwrap()
        .starts_with("text/plain"));
    assert!(body.contains("graphql_operations_total 1"), "{body}");
    assert!(body.contains("http_requests_total{route=\"/graphql\",status=\"2xx\"} 1"));
    assert!(body.contains("db_pool_connections"));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn cached_taxonomies_are_invalidated_on_write(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let editor = app.user_with_role("editor1", "editor").await;
    let list = || async { data(app.gql("{ tags { name } }", json!({})).await)["tags"].clone() };
    let names = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    };

    let before = names(&list().await); // fills the cache
    assert!(!before.contains(&"Recém criada".to_string()));
    let created = data(
        app.as_user(
            &editor,
            r#"mutation { createTerm(kind: TAG, input: { name: "Recém criada" }) { id } }"#,
            json!({}),
        )
        .await,
    );
    assert!(names(&list().await).contains(&"Recém criada".to_string()));

    let id = created["createTerm"]["id"].as_str().unwrap();
    data(
        app.as_user(
            &editor,
            &format!("mutation {{ deleteTerm(kind: TAG, id: \"{id}\") {{ id }} }}"),
            json!({}),
        )
        .await,
    );
    assert_eq!(names(&list().await), before);
}
