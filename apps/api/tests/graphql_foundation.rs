//! GraphQL foundation: schema contract, queries, pagination, errors and limits.

mod common;

use std::collections::HashSet;

use common::{data, error_code, TestApp};
use serde_json::json;
use sqlx::PgPool;

#[test]
fn schema_documentation_is_up_to_date() {
    let committed = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/api/schema.graphql"
    ))
    .expect("docs/api/schema.graphql exists")
    .replace("\r\n", "\n");
    assert_eq!(
        committed.trim(),
        graphql::sdl().trim(),
        "schema changed: run `cargo run -p api -- export-schema > docs/api/schema.graphql`"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn health_query(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let d = data(
        app.gql("{ health { status version database } }", json!({}))
            .await,
    );
    assert_eq!(d["health"]["status"], "ok");
    assert_eq!(d["health"]["database"], true);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn me_is_null_for_anonymous(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let d = data(app.gql("{ me { id } }", json!({})).await);
    assert!(d["me"].is_null());
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn works_lists_only_published_with_relations(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let d = data(
        app.gql(
            "{ works(first: 50) { totalCount nodes { slug publicationStatus genres { slug } authors { name } } } }",
            json!({}),
        )
        .await,
    );
    let works = d["works"]["nodes"].as_array().unwrap();
    assert_eq!(d["works"]["totalCount"], 4);
    assert!(works.iter().all(|w| w["publicationStatus"] == "PUBLISHED"));
    assert!(works.iter().all(|w| w["slug"] != "rascunho-sem-titulo"));
    let neon = works
        .iter()
        .find(|w| w["slug"] == "jardim-de-neon")
        .unwrap();
    assert_eq!(neon["authors"][0]["name"], "Helena Moura");
    assert!(neon["genres"]
        .as_array()
        .unwrap()
        .iter()
        .any(|g| g["slug"] == "drama"));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn cursor_pagination_walks_all_pages_without_overlap(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    for sort in [
        "TITLE_ASC",
        "UPDATED_DESC",
        "POPULAR",
        "LATEST_CHAPTER",
        "CREATED_DESC",
    ] {
        let mut seen = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let d = data(
                app.gql(
                    "query($sort: WorkSort!, $after: String) { works(first: 3, sort: $sort, after: $after) { nodes { id } pageInfo { hasNextPage endCursor } } }",
                    json!({ "sort": sort, "after": after }),
                )
                .await,
            );
            let conn = &d["works"];
            seen.extend(
                conn["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n["id"].to_string()),
            );
            if conn["pageInfo"]["hasNextPage"] == false {
                break;
            }
            after = Some(conn["pageInfo"]["endCursor"].as_str().unwrap().to_string());
        }
        assert_eq!(seen.len(), 4, "sort {sort}");
        assert_eq!(
            seen.iter().collect::<HashSet<_>>().len(),
            4,
            "duplicates with sort {sort}"
        );
    }
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn popular_sort_orders_by_views(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let d = data(
        app.gql(
            "{ works(sort: POPULAR) { nodes { viewCount } } }",
            json!({}),
        )
        .await,
    );
    let views: Vec<i64> = d["works"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["viewCount"].as_i64().unwrap())
        .collect();
    let mut sorted = views.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(views, sorted);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn filters_combine(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let q = "query($f: WorkFilterInput) { works(filter: $f) { totalCount nodes { slug } } }";

    let d = data(app.gql(q, json!({ "f": { "search": "neon" } })).await);
    assert_eq!(d["works"]["nodes"][0]["slug"], "jardim-de-neon");

    // search also matches creators
    let d = data(app.gql(q, json!({ "f": { "search": "lin wei" } })).await);
    assert_eq!(d["works"]["nodes"][0]["slug"], "o-ultimo-dragao-de-jade");

    let d = data(app.gql(q, json!({ "f": { "types": ["MANGA"] } })).await);
    assert_eq!(d["works"]["totalCount"], 2);

    let d = data(
        app.gql(
            q,
            json!({ "f": { "types": ["MANGA"], "statuses": ["HIATUS"] } }),
        )
        .await,
    );
    assert_eq!(d["works"]["nodes"][0]["slug"], "cafe-na-lua");

    let fantasy = "0193f000-0000-7000-8000-000000000105";
    let action = "0193f000-0000-7000-8000-000000000101";
    let d = data(app.gql(q, json!({ "f": { "genreIds": [fantasy] } })).await);
    assert_eq!(d["works"]["totalCount"], 2);
    let d = data(
        app.gql(q, json!({ "f": { "genreIds": [fantasy, action] } }))
            .await,
    );
    assert_eq!(
        d["works"]["totalCount"], 1,
        "genre filter requires all genres"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn work_by_id_and_slug_hides_drafts(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let d = data(
        app.gql(
            r#"{ work(slug: "cafe-na-lua") { id title type } }"#,
            json!({}),
        )
        .await,
    );
    assert_eq!(d["work"]["type"], "MANGA");
    let id = d["work"]["id"].clone();
    let d = data(
        app.gql(
            "query($id: ID) { work(id: $id) { slug } }",
            json!({ "id": id }),
        )
        .await,
    );
    assert_eq!(d["work"]["slug"], "cafe-na-lua");

    let d = data(
        app.gql(
            r#"{ work(id: "0193f000-0000-7000-8000-000000000505") { id } }"#,
            json!({}),
        )
        .await,
    );
    assert!(
        d["work"].is_null(),
        "draft must be hidden from anonymous users"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn taxonomies(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let d = data(
        app.gql(
            "{ genres { slug name } categories { slug } tags { slug } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(d["genres"].as_array().unwrap().len(), 9);
    assert_eq!(d["categories"].as_array().unwrap().len(), 4);
    assert!(!d["tags"].as_array().unwrap().is_empty());
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn errors_have_consistent_codes(pool: PgPool) {
    let app = TestApp::seeded(pool).await;

    let res = app
        .gql(r#"{ work(id: "not-a-uuid") { id } }"#, json!({}))
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");
    assert_eq!(res["errors"][0]["extensions"]["fields"][0]["field"], "id");
    assert!(res["errors"][0]["extensions"]["requestId"].is_string());

    let res = app
        .gql("{ works(first: 500) { totalCount } }", json!({}))
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");

    let res = app
        .gql(r#"{ works(after: "garbage") { totalCount } }"#, json!({}))
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");

    let res = app
        .gql(
            "{ works(filter: { includeDeleted: true }) { totalCount } }",
            json!({}),
        )
        .await;
    assert_eq!(error_code(&res), "UNAUTHENTICATED");

    let res = app
        .gql("{ genres(includeDeleted: true) { id } }", json!({}))
        .await;
    assert_eq!(error_code(&res), "UNAUTHENTICATED");

    let res = app.gql("{ doesNotExist }", json!({})).await;
    assert_eq!(error_code(&res), "GRAPHQL_VALIDATION_FAILED");

    let res = app.gql("{ works { nodes { ", json!({})).await;
    assert_eq!(error_code(&res), "GRAPHQL_VALIDATION_FAILED");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn query_depth_and_complexity_are_limited(pool: PgPool) {
    let app = TestApp::new(pool).await;
    // 16 levels of nesting exceeds the depth limit (15).
    let deep = format!(
        "{{ __schema {{ types {{ {}name{} }} }} }}",
        "ofType { ".repeat(14),
        " }".repeat(14)
    );
    let res = app.gql(&deep, json!({})).await;
    assert!(
        res["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("nested too deep"),
        "{res}"
    );

    // 100 works x many fields x relations exceeds complexity.
    let fields = "id slug title synopsis genres { id name slug } tags { id name slug } authors { id name } artists { id name } categories { id name }";
    let heavy = format!("{{ a: works(first: 100) {{ nodes {{ {fields} }} }} b: works(first: 100) {{ nodes {{ {fields} }} }} }}");
    let res = app.gql(&heavy, json!({})).await;
    assert!(
        res["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("too complex"),
        "{res}"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn introspection_works_in_development(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let d = data(
        app.gql("{ __schema { queryType { name } } }", json!({}))
            .await,
    );
    assert_eq!(d["__schema"]["queryType"]["name"], "Query");
}
