//! Groups that translate: who they are, and the credits of chapters.

use crate::common::{data, error_code, png, Session, TestApp};
use serde_json::{json, Value};
use sqlx::PgPool;

pub const WORK: &str = "0193f000-0000-7000-8000-000000000501";
const SAVE: &str = "mutation($id: ID, $i: GroupInput!) { saveGroup(id: $id, input: $i) { id slug name description donationUrl links { label url } status } }";
const STATUS: &str = "mutation($id: ID!, $s: GroupStatus!, $n: String! = \"\") { setGroupStatus(id: $id, status: $s, note: $n) { status statusNote } }";
const CREDIT: &str = "mutation($c: [ID!]!, $g: [ID!]!) { creditChapters(chapterIds: $c, groupIds: $g) { id groups { name } } }";
const GROUP: &str = "query($s: String) { group(slug: $s) { name status statusNote workCount chapterCount chapters { totalCount nodes { id groups { name } } } } }";

pub async fn new_group(app: &TestApp, admin: &Session, name: &str) -> String {
    let d = data(
        app.as_user(admin, SAVE, json!({ "i": { "name": name } }))
            .await,
    );
    d["saveGroup"]["id"].as_str().unwrap().to_string()
}

/// Published chapters of the work, in reading order.
pub async fn chapters(app: &TestApp) -> Vec<String> {
    let q = "query($id: ID!) { work(id: $id) { chapters(first: 100) { nodes { id } } } }";
    let d = data(app.gql(q, json!({ "id": WORK })).await);
    d["work"]["chapters"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn groups_are_written_by_who_manages_them(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let input = json!({ "name": " Lua  Cheia ", "description": "Um grupo.", "donationUrl": "https://apoia.se/lua",
        "links": [{ "label": "Discord", "url": "https://discord.gg/lua" }] });

    for who in [None, Some(&editor)] {
        let r = app
            .gql_with(SAVE, json!({ "i": input }), who.map(|s| s.access.as_str()))
            .await;
        assert_ne!(error_code(&r), "", "{r}");
        assert!(r["data"].is_null());
    }
    let g = data(app.as_user(&admin, SAVE, json!({ "i": input })).await)["saveGroup"].clone();
    assert_eq!(
        (g["slug"].as_str(), g["name"].as_str()),
        (Some("lua-cheia"), Some("Lua Cheia"))
    );
    assert_eq!(g["links"][0]["url"], "https://discord.gg/lua");

    // the same name, whatever the case, and addresses that do harm
    let r = app
        .as_user(
            &admin,
            SAVE,
            json!({ "i": { "name": "LUA CHEIA", "slug": "outra" } }),
        )
        .await;
    assert_eq!(error_code(&r), "CONFLICT");
    for url in [
        "javascript:alert(1)",
        "http://site.com",
        "https://known.com@other.com",
    ] {
        let r = app
            .as_user(
                &admin,
                SAVE,
                json!({ "i": { "name": "Outra", "donationUrl": url } }),
            )
            .await;
        assert_eq!(error_code(&r), "BAD_USER_INPUT", "{url}");
    }

    // what is left out is cleared, and the change is in the audit
    let id = g["id"].as_str().unwrap();
    let r = data(
        app.as_user(
            &admin,
            SAVE,
            json!({ "id": id, "i": { "name": "Lua Nova", "slug": "lua-cheia" } }),
        )
        .await,
    );
    assert_eq!(r["saveGroup"]["donationUrl"], Value::Null);
    assert_eq!(r["saveGroup"]["links"], json!([]));
    let logs: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE entity_type = 'group' AND action IN ('group.created', 'group.updated')")
        .fetch_one(&app.pool).await.unwrap();
    assert_eq!(logs, 2);

    let list = data(
        app.gql(
            "{ groups(search: \"lúa\") { totalCount nodes { name } } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(list["groups"]["totalCount"], 1);
    let r = app
        .gql("{ groups(status: SUSPENDED) { totalCount } }", Value::Null)
        .await;
    assert_eq!(error_code(&r), "UNAUTHENTICATED");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn chapters_are_credited_to_groups(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let (a, b) = (
        new_group(&app, &admin, "Grupo A").await,
        new_group(&app, &admin, "Grupo B").await,
    );
    let ch = chapters(&app).await;
    assert!(ch.len() >= 2);

    let r = app
        .as_user(&editor, CREDIT, json!({ "c": [ch[0]], "g": [a] }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    // together, in the order chosen
    let r = data(
        app.as_user(&admin, CREDIT, json!({ "c": [ch[0], ch[1]], "g": [b, a] }))
            .await,
    );
    for c in r["creditChapters"].as_array().unwrap() {
        assert_eq!(
            c["groups"],
            json!([{ "name": "Grupo B" }, { "name": "Grupo A" }])
        );
    }
    // the credits are replaced, not added
    data(
        app.as_user(&admin, CREDIT, json!({ "c": [ch[0]], "g": [a] }))
            .await,
    );
    let page = data(app.gql(GROUP, json!({ "s": "grupo-a" })).await)["group"].clone();
    assert_eq!(
        (page["workCount"].as_i64(), page["chapterCount"].as_i64()),
        (Some(1), Some(2))
    );
    assert_eq!(page["chapters"]["totalCount"], 2);
    let of_b = data(app.gql(GROUP, json!({ "s": "grupo-b" })).await)["group"].clone();
    assert_eq!(of_b["chapterCount"], 1);

    // the work says who, and the catalog finds it
    let q = "query($id: ID!, $g: ID!) { work(id: $id) { groups { name } } works(filter: { groupId: $g }) { nodes { id } } }";
    let d = data(app.gql(q, json!({ "id": WORK, "g": a })).await);
    assert_eq!(
        d["work"]["groups"],
        json!([{ "name": "Grupo A" }, { "name": "Grupo B" }])
    );
    assert_eq!(d["works"]["nodes"], json!([{ "id": WORK }]));

    // drafts don't count for readers
    sqlx::query("UPDATE chapters SET publication_status = 'draft' WHERE id = $1::uuid")
        .bind(&ch[0])
        .execute(&app.pool)
        .await
        .unwrap();
    let page = data(app.gql(GROUP, json!({ "s": "grupo-a" })).await)["group"].clone();
    assert_eq!(page["chapterCount"], 1);

    // a chapter or a group that doesn't exist changes nothing
    let ghost = "0193f000-0000-7000-8000-00000000ffff";
    for v in [
        json!({ "c": [ch[1], ghost], "g": [a] }),
        json!({ "c": [ch[1]], "g": [ghost] }),
    ] {
        assert_eq!(
            error_code(&app.as_user(&admin, CREDIT, v).await),
            "NOT_FOUND"
        );
    }
    let r = app
        .as_user(&admin, CREDIT, json!({ "c": [ch[1]], "g": [a, a] }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_suspended_group_disappears_and_a_closed_one_stays(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let id = new_group(&app, &admin, "Grupo A").await;
    let ch = chapters(&app).await;
    data(
        app.as_user(&admin, CREDIT, json!({ "c": [ch[0]], "g": [id] }))
            .await,
    );

    let r = app
        .as_user(&admin, STATUS, json!({ "id": id, "s": "SUSPENDED" }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT", "it needs a reason");
    data(
        app.as_user(
            &admin,
            STATUS,
            json!({ "id": id, "s": "SUSPENDED", "n": "Envios sem autorização." }),
        )
        .await,
    );
    let q = "query($c: ID!, $g: ID!) { group(id: $g) { name } chapter(id: $c) { groups { name } } groups { totalCount } works(filter: { groupId: $g }) { totalCount } }";
    let vars = json!({ "c": ch[0], "g": id });
    let d = data(app.gql(q, vars.clone()).await);
    assert_eq!(d["group"], Value::Null);
    assert_eq!(d["chapter"]["groups"], json!([]), "the chapter stays");
    assert_eq!(
        (&d["groups"]["totalCount"], &d["works"]["totalCount"]),
        (&json!(0), &json!(0))
    );
    let d = data(app.as_user(&admin, GROUP, json!({ "s": "grupo-a" })).await);
    assert_eq!(d["group"]["statusNote"], "Envios sem autorização.");

    data(
        app.as_user(&admin, STATUS, json!({ "id": id, "s": "CLOSED" }))
            .await,
    );
    let d = data(app.gql(q, vars).await);
    assert_eq!(d["group"]["name"], "Grupo A");
    assert_eq!(d["groups"]["totalCount"], 1);
    // the reason is not for readers
    let d = data(app.gql(GROUP, json!({ "s": "grupo-a" })).await);
    assert_eq!(d["group"]["statusNote"], Value::Null);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_picture_of_a_group(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let id = new_group(&app, &admin, "Grupo A").await;
    let q = "mutation($id: ID!, $f: Upload) { setGroupLogo(id: $id, file: $f) { logo { url width variants { width } } } }";
    let file = || {
        vec![(
            "variables.f".to_string(),
            "logo.png".to_string(),
            png(400, 400),
        )]
    };
    let vars = json!({ "id": id, "f": null });

    let (_, r) = app
        .upload(Some(&editor.access), q, vars.clone(), file())
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    for _ in 0..2 {
        let (_, r) = app
            .upload(Some(&admin.access), q, vars.clone(), file())
            .await;
        assert_eq!(data(r)["setGroupLogo"]["logo"]["width"], 400);
    }
    let live =
        "SELECT count(*) FROM media WHERE storage_key LIKE 'groups/%' AND deleted_at IS NULL";
    let n: i64 = sqlx::query_scalar(live).fetch_one(&app.pool).await.unwrap();
    assert_eq!(n, 1, "the old one is thrown away");
    let r = data(app.as_user(&admin, q, vars).await);
    assert_eq!(r["setGroupLogo"]["logo"], Value::Null);
    let n: i64 = sqlx::query_scalar(live).fetch_one(&app.pool).await.unwrap();
    assert_eq!(n, 0);
}

// ----- people ------------------------------------------------------------------

const ADD: &str =
    "mutation($c: ID!, $f: [Upload!]!) { uploadPages(chapterId: $c, files: $f) { id } }";

/// Turns the second step on without going through the codes.
pub async fn second_step(app: &TestApp, s: &Session) {
    sqlx::query(
        "INSERT INTO two_factor (user_id, secret, enabled_at) VALUES ($1::uuid, '\\x00', now())",
    )
    .bind(&s.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
}

/// Puts someone in the group, who accepts.
pub async fn join(app: &TestApp, by: &Session, group: &str, s: &Session, name: &str, role: &str) {
    let q = "mutation($g: ID!, $u: String!, $r: GroupRole!) { inviteToGroup(id: $g, username: $u, role: $r) { id } }";
    data(
        app.as_user(by, q, json!({ "g": group, "u": name, "r": role }))
            .await,
    );
    let q = "mutation($g: ID!) { answerGroupInvite(id: $g, accept: true) }";
    data(app.as_user(s, q, json!({ "g": group })).await);
}

pub async fn assign(app: &TestApp, admin: &Session, group: &str, on: bool) {
    let q = "mutation($g: ID!, $w: [ID!]!, $a: Boolean!) { assignGroupWorks(id: $g, workIds: $w, assigned: $a) { assignedWorks { id } } }";
    data(
        app.as_user(admin, q, json!({ "g": group, "w": [WORK], "a": on }))
            .await,
    );
}

pub async fn new_chapter(app: &TestApp, s: &Session, group: Option<&str>, number: f64) -> Value {
    let q = "mutation($w: ID!, $g: ID, $n: Float!) { createChapter(workId: $w, groupId: $g, input: { number: $n }) { id position publicationStatus groups { id } } }";
    app.as_user(s, q, json!({ "w": WORK, "g": group, "n": number }))
        .await
}

pub async fn add_page(app: &TestApp, s: &Session, chapter: &str) -> Value {
    let files = vec![(
        "variables.f.0".to_string(),
        "1.png".to_string(),
        png(300, 400),
    )];
    app.upload(
        Some(&s.access),
        ADD,
        json!({ "c": chapter, "f": [null] }),
        files,
    )
    .await
    .1
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn people_enter_a_group_by_accepting(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let leader = app.register("lider").await;
    let ana = app.register("ana").await;
    let outsider = app.register("fora").await;
    let g = new_group(&app, &admin, "Grupo A").await;
    let invite = "mutation($g: ID!, $u: String!, $r: GroupRole! = MEMBER) { inviteToGroup(id: $g, username: $u, role: $r) { id } }";
    let mine = "{ me { needsTwoFactor groups { role joinedAt ready group { name } } } myNotifications { nodes { kind group { name } chapter { id } } } unreadNotificationCount }";

    // only an invitation until the person answers, in the bell
    data(
        app.as_user(
            &admin,
            invite,
            json!({ "g": g, "u": "@Lider", "r": "LEADER" }),
        )
        .await,
    );
    let d = data(app.as_user(&leader, mine, json!({})).await);
    assert_eq!(d["me"]["groups"][0]["joinedAt"], Value::Null);
    assert_eq!(d["me"]["groups"][0]["ready"], false);
    assert_eq!(
        d["myNotifications"]["nodes"],
        json!([{ "kind": "GROUP_INVITE", "group": { "name": "Grupo A" }, "chapter": null }])
    );
    assert_eq!(d["unreadNotificationCount"], 1);
    let r = app
        .as_user(&leader, invite, json!({ "g": g, "u": "ana" }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    let answer = "mutation($g: ID!, $a: Boolean!) { answerGroupInvite(id: $g, accept: $a) }";
    let r = app
        .as_user(&outsider, answer, json!({ "g": g, "a": true }))
        .await;
    assert_eq!(error_code(&r), "NOT_FOUND");
    data(
        app.as_user(&leader, answer, json!({ "g": g, "a": true }))
            .await,
    );

    // who leads can't do anything before the second step
    let d = data(app.as_user(&leader, mine, json!({})).await);
    assert_eq!(d["me"]["needsTwoFactor"], true);
    assert_eq!(d["me"]["groups"][0]["ready"], false);
    let r = app
        .as_user(&leader, invite, json!({ "g": g, "u": "ana" }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    second_step(&app, &leader).await;
    let d = data(app.as_user(&leader, mine, json!({})).await);
    assert_eq!(d["me"]["needsTwoFactor"], false);
    assert_eq!(d["me"]["groups"][0]["ready"], true);

    // invites members, not leaders, nor whoever blocked them or doesn't exist
    let r = app
        .as_user(
            &leader,
            invite,
            json!({ "g": g, "u": "ana", "r": "LEADER" }),
        )
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    let r = app
        .as_user(&leader, invite, json!({ "g": g, "u": "ninguem" }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    sqlx::query("INSERT INTO user_blocks (user_id, blocked_id) VALUES ($1::uuid, $2::uuid)")
        .bind(&outsider.user_id)
        .bind(&leader.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
    let r = app
        .as_user(&leader, invite, json!({ "g": g, "u": "fora" }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    join(&app, &leader, &g, &ana, "ana", "MEMBER").await;
    let r = app
        .as_user(&leader, invite, json!({ "g": g, "u": "ana" }))
        .await;
    assert_eq!(error_code(&r), "CONFLICT");

    // the team is for the team
    let team = "query($g: ID!) { group(id: $g) { team { username role twoFactor } assignedWorks { id } } }";
    let d = data(app.as_user(&ana, team, json!({ "g": g })).await);
    assert_eq!(
        d["group"]["team"],
        json!([{ "username": "lider", "role": "LEADER", "twoFactor": true }, { "username": "ana", "role": "MEMBER", "twoFactor": false }])
    );
    let d = data(app.as_user(&outsider, team, json!({ "g": g })).await);
    assert_eq!(d["group"], json!({ "team": null, "assignedWorks": null }));

    // the leader writes the page, but not the name; a member writes nothing
    let input =
        json!({ "id": g, "i": { "name": "Outro nome", "slug": "outro", "description": "Oi." } });
    let d = data(app.as_user(&leader, SAVE, input.clone()).await);
    assert_eq!(
        (&d["saveGroup"]["name"], &d["saveGroup"]["description"]),
        (&json!("Grupo A"), &json!("Oi."))
    );
    assert_eq!(
        error_code(&app.as_user(&ana, SAVE, input).await),
        "FORBIDDEN"
    );
    let r = app
        .as_user(&leader, STATUS, json!({ "id": g, "s": "CLOSED" }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");

    // a member can't remove anyone, but leaves
    let remove = "mutation($g: ID!, $u: ID) { removeFromGroup(id: $g, userId: $u) }";
    let r = app
        .as_user(&ana, remove, json!({ "g": g, "u": leader.user_id }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    data(app.as_user(&ana, remove, json!({ "g": g })).await);
    let d = data(app.as_user(&ana, mine, json!({})).await);
    assert_eq!(d["me"]["groups"], json!([]));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_group_only_touches_its_own_drafts(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let (ana, bia) = (app.register("ana").await, app.register("bia").await);
    let a = new_group(&app, &admin, "Grupo A").await;
    let b = new_group(&app, &admin, "Grupo B").await;
    join(&app, &admin, &a, &ana, "ana", "MEMBER").await;
    join(&app, &admin, &b, &bia, "bia", "MEMBER").await;
    let public = chapters(&app).await;

    // not before the site says which works it translates
    assert_eq!(
        error_code(&new_chapter(&app, &ana, Some(&a), 0.5).await),
        "FORBIDDEN"
    );
    assign(&app, &admin, &a, true).await;
    assign(&app, &admin, &b, true).await;
    assert_eq!(
        error_code(&new_chapter(&app, &ana, None, 0.5).await),
        "FORBIDDEN"
    );
    assert_eq!(
        error_code(&new_chapter(&app, &ana, Some(&b), 0.5).await),
        "FORBIDDEN"
    );
    let c = data(new_chapter(&app, &ana, Some(&a), 0.5).await)["createChapter"].clone();
    assert_eq!(c["position"], 1, "by its number, before chapter 1");
    assert_eq!(c["groups"], json!([{ "id": a }]));
    let id = c["id"].as_str().unwrap().to_string();
    data(add_page(&app, &ana, &id).await);
    data(add_page(&app, &ana, &id).await);
    let see = "query($id: ID!, $w: ID!) { chapter(id: $id) { pages { id } work { title } } work(id: $w) { volumes(includeDeleted: true) { id } chapters(first: 100, includeHidden: true) { nodes { id } } } }";
    let d = data(app.as_user(&ana, see, json!({ "id": id, "w": WORK })).await);
    let pages = d["chapter"]["pages"].as_array().unwrap().clone();
    assert_eq!(pages.len(), 2);
    let listed = |d: &Value| -> Vec<String> {
        d["work"]["chapters"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(listed(&d)[0], id);
    assert_eq!(listed(&d).len(), public.len() + 1);

    // nobody else sees it, and the other group doesn't see it in the work
    let d = data(app.as_user(&bia, see, json!({ "id": id, "w": WORK })).await);
    assert_eq!(d["chapter"], Value::Null);
    assert_eq!(listed(&d), public);
    let r = app
        .as_user(
            &app.register("leitor").await,
            see,
            json!({ "id": id, "w": WORK }),
        )
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");

    // every way of changing it, for the other group, a reader and nobody
    let p0 = pages[0]["id"].as_str().unwrap();
    let p1 = pages[1]["id"].as_str().unwrap();
    let changes = [
        (
            "mutation($id: ID!) { updateChapter(id: $id, input: { title: \"x\" }) { id } }",
            json!({ "id": id }),
        ),
        (
            "mutation($id: ID!) { deleteChapter(id: $id) { id } }",
            json!({ "id": id }),
        ),
        (
            "mutation($id: ID!, $p: [ID!]!) { reorderPages(chapterId: $id, pageIds: $p) { id } }",
            json!({ "id": id, "p": [p1, p0] }),
        ),
        (
            "mutation($id: ID!, $p: [ID!]!) { deletePages(chapterId: $id, pageIds: $p) { id } }",
            json!({ "id": id, "p": [p1] }),
        ),
    ];
    let staff_only = [
        ("mutation($id: ID!) { publishChapter(id: $id) { id } }", json!({ "id": id })),
        ("mutation($id: ID!) { unpublishChapter(id: $id) { id } }", json!({ "id": id })),
        ("mutation($id: ID!) { scheduleChapter(id: $id, at: \"2099-01-01T00:00:00Z\") { id } }", json!({ "id": id })),
        ("mutation($c: [ID!]!, $g: [ID!]!) { creditChapters(chapterIds: $c, groupIds: $g) { id } }", json!({ "c": public, "g": [a] })),
        ("mutation($w: ID!, $c: [ID!]!) { reorderChapters(workId: $w, chapterIds: $c) { id } }", json!({ "w": WORK, "c": public })),
        ("mutation($w: ID!) { createVolume(workId: $w, input: { number: 9 }) { id } }", json!({ "w": WORK })),
        ("mutation($w: ID!) { updateWork(id: $w, input: { title: \"x\" }) { id } }", json!({ "w": WORK })),
        ("mutation($w: ID!) { deleteWork(id: $w) { id } }", json!({ "w": WORK })),
        ("query($w: ID!) { paidChapters(workId: $w) { days } }", json!({ "w": WORK })),
        ("mutation($g: ID!, $w: [ID!]!) { assignGroupWorks(id: $g, workIds: $w) { id } }", json!({ "g": a, "w": [WORK] })),
        ("{ users { totalCount } }", json!({})),
        ("{ auditLogs { totalCount } }", json!({})),
        ("{ sales { totalCount } billingTotals { __typename } }", json!({})),
        ("mutation { saveSitePage(page: ABOUT, body: \"x\") { body } }", json!({})),
    ];
    for (q, v) in &changes {
        for who in [&bia, &app.register(&format!("r{}", q.len())).await] {
            assert_eq!(
                error_code(&app.as_user(who, q, v.clone()).await),
                "FORBIDDEN",
                "{q}"
            );
        }
    }
    assert_eq!(error_code(&add_page(&app, &bia, &id).await), "FORBIDDEN");
    for (q, v) in &staff_only {
        let r = app.as_user(&ana, q, v.clone()).await;
        assert_eq!(error_code(&r), "FORBIDDEN", "{q}: {r}");
    }

    // a chapter of the site, even credited, is not a draft of the group
    data(
        app.as_user(&admin, CREDIT, json!({ "c": [public[0]], "g": [a] }))
            .await,
    );
    let rename = "mutation($id: ID!) { updateChapter(id: $id, input: { title: \"x\" }) { id } }";
    let r = app.as_user(&ana, rename, json!({ "id": public[0] })).await;
    assert_eq!(error_code(&r), "CONFLICT");
    assert_eq!(
        error_code(&add_page(&app, &ana, &public[0]).await),
        "CONFLICT"
    );
    let r = app.as_user(&ana, rename, json!({ "id": public[1] })).await;
    assert_eq!(error_code(&r), "FORBIDDEN");

    // its own: reorder, remove, rename, trash and back
    for (q, v) in [&changes[2], &changes[3], &changes[0], &changes[1]] {
        data(app.as_user(&ana, q, v.clone()).await);
    }
    let restore = "mutation($id: ID!) { restoreChapter(id: $id) { id } }";
    data(app.as_user(&ana, restore, json!({ "id": id })).await);

    // off the air for copyright: not even its own
    sqlx::query("UPDATE chapters SET taken_down = true WHERE id = $1::uuid")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();
    let r = app.as_user(&ana, rename, json!({ "id": id })).await;
    assert_eq!(error_code(&r), "CONFLICT");
    sqlx::query("UPDATE chapters SET taken_down = false WHERE id = $1::uuid")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();

    // without the work, or suspended, it stops at once
    assign(&app, &admin, &a, false).await;
    let r = app.as_user(&ana, rename, json!({ "id": id })).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    assign(&app, &admin, &a, true).await;
    data(app.as_user(&ana, rename, json!({ "id": id })).await);
    data(
        app.as_user(
            &admin,
            STATUS,
            json!({ "id": a, "s": "SUSPENDED", "n": "Sem autorização." }),
        )
        .await,
    );
    let r = app.as_user(&ana, rename, json!({ "id": id })).await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    assert_eq!(error_code(&add_page(&app, &ana, &id).await), "FORBIDDEN");
}

// ----- sending and reviewing ------------------------------------------------------

const SEND: &str = "mutation($id: ID!, $a: Boolean!, $at: DateTime) { submitChapter(id: $id, authorized: $a, at: $at) { publicationStatus scheduledAt review { state publishAt submittedBy } } }";
const REVIEW: &str = "mutation($id: ID!, $a: Boolean!, $n: String! = \"\") { reviewChapter(id: $id, approve: $a, note: $n) { publicationStatus scheduledAt } }";
const QUEUE: &str = "{ waitingFromGroups { chapters suggestions } chaptersToReview { totalCount nodes { submittedBy group { name } chapter { id displayNumber } } } }";
const LIMITS: &str = "mutation($g: ID!, $t: Boolean!, $mb: Int! = 5000, $n: Int! = 20) { setGroupLimits(id: $g, trusted: $t, maxMegabytes: $mb, maxChaptersDay: $n) { limits { trusted maxMegabytes usedMegabytes maxChaptersDay chaptersToday } } }";
const RENAME: &str =
    "mutation($id: ID!) { updateChapter(id: $id, input: { title: \"x\" }) { id } }";

/// A group with the work, a member, and a draft with a page.
async fn ready(app: &TestApp, admin: &Session) -> (String, Session, String) {
    let ana = app.register("ana").await;
    let g = new_group(app, admin, "Grupo A").await;
    join(app, admin, &g, &ana, "ana", "MEMBER").await;
    assign(app, admin, &g, true).await;
    let c = data(new_chapter(app, &ana, Some(&g), 77.5).await);
    let id = c["createChapter"]["id"].as_str().unwrap().to_string();
    data(add_page(app, &ana, &id).await);
    (g, ana, id)
}

async fn notices(app: &TestApp, s: &Session) -> Value {
    let q = "{ myNotifications { nodes { kind subject note } } }";
    data(app.as_user(s, q, json!({})).await)["myNotifications"]["nodes"].clone()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_chapter_is_sent_returned_and_approved(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let (_, ana, id) = ready(&app, &admin).await;

    // nothing without the declaration, which is recorded word for word
    let r = app
        .as_user(&ana, SEND, json!({ "id": id, "a": false }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    let r = app
        .as_user(&admin, SEND, json!({ "id": id, "a": true }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN", "the site publishes, not sends");
    let d = data(
        app.as_user(&ana, SEND, json!({ "id": id, "a": true }))
            .await,
    )["submitChapter"]
        .clone();
    assert_eq!(d["publicationStatus"], "DRAFT");
    assert_eq!(d["review"]["state"], "WAITING");
    let said: (String, String, String) =
        sqlx::query_as("SELECT group_name, subject, statement FROM chapter_declarations")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(said.0, "Grupo A");
    assert!(said.1.ends_with("· Capítulo 77,5"), "{}", said.1);
    let text = data(app.gql("{ groupDeclaration }", json!({})).await);
    assert_eq!(text["groupDeclaration"], said.2);

    // while it waits nobody of the group changes it
    for r in [
        app.as_user(&ana, RENAME, json!({ "id": id })).await,
        app.as_user(&ana, SEND, json!({ "id": id, "a": true }))
            .await,
        add_page(&app, &ana, &id).await,
    ] {
        assert_eq!(error_code(&r), "CONFLICT");
    }
    for who in [&ana, &editor] {
        assert_eq!(
            error_code(&app.as_user(who, QUEUE, json!({})).await),
            "FORBIDDEN"
        );
        let r = app
            .as_user(who, REVIEW, json!({ "id": id, "a": true }))
            .await;
        assert_eq!(error_code(&r), "FORBIDDEN");
    }
    let q = data(app.as_user(&admin, QUEUE, json!({})).await);
    assert_eq!(q["waitingFromGroups"]["chapters"], 1);
    assert_eq!(
        q["chaptersToReview"]["nodes"][0]["chapter"]["displayNumber"],
        "77.5"
    );

    // returned with a reason, which arrives
    let r = app
        .as_user(&admin, REVIEW, json!({ "id": id, "a": false }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    data(
        app.as_user(
            &admin,
            REVIEW,
            json!({ "id": id, "a": false, "n": "Falta a página 2." }),
        )
        .await,
    );
    let n = notices(&app, &ana).await;
    assert_eq!(n[0]["kind"], "GROUP_RETURNED");
    assert_eq!(n[0]["note"], "Falta a página 2.");
    data(add_page(&app, &ana, &id).await);

    // taken back, sent again for a date, approved: waits for its time
    let back = "mutation($id: ID!) { withdrawChapter(id: $id) { review { state } } }";
    let at = "2099-01-01T12:00:00Z";
    let send = json!({ "id": id, "a": true, "at": at });
    data(app.as_user(&ana, SEND, send.clone()).await);
    data(app.as_user(&ana, back, json!({ "id": id })).await);
    assert_eq!(
        error_code(&app.as_user(&ana, back, json!({ "id": id })).await),
        "CONFLICT"
    );
    data(app.as_user(&ana, SEND, send).await);
    let d = data(
        app.as_user(&admin, REVIEW, json!({ "id": id, "a": true }))
            .await,
    );
    assert_eq!(d["reviewChapter"]["publicationStatus"], "DRAFT");
    assert!(d["reviewChapter"]["scheduledAt"].is_string());
    let r = app.as_user(&ana, RENAME, json!({ "id": id })).await;
    assert_eq!(error_code(&r), "CONFLICT", "approved as it is");

    // the site publishes it before the time
    let publish =
        "mutation($id: ID!) { publishChapter(id: $id) { publicationStatus review { state } } }";
    let d = data(app.as_user(&admin, publish, json!({ "id": id })).await);
    assert_eq!(d["publishChapter"]["review"]["state"], "APPROVED");
    let approved: Vec<Value> = notices(&app, &ana).await.as_array().unwrap().clone();
    let count = approved
        .iter()
        .filter(|n| n["kind"] == "GROUP_APPROVED")
        .count();
    assert_eq!(count, 1, "once");
    // it can't be reviewed again, and is not the group's to take down
    let r = app
        .as_user(&admin, REVIEW, json!({ "id": id, "a": true }))
        .await;
    assert_eq!(error_code(&r), "CONFLICT");
    let off = "mutation($id: ID!) { unpublishChapter(id: $id) { publicationStatus } }";
    let r = app.as_user(&ana, off, json!({ "id": id })).await;
    assert_eq!(error_code(&r), "CONFLICT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_trusted_group_publishes_by_itself(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let (g, ana, id) = ready(&app, &admin).await;
    let r = app
        .as_user(&ana, LIMITS, json!({ "g": g, "t": true }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    data(
        app.as_user(&admin, LIMITS, json!({ "g": g, "t": true }))
            .await,
    );

    let publish = "mutation($id: ID!) { publishChapter(id: $id) { id } }";
    let r = app.as_user(&ana, publish, json!({ "id": id })).await;
    assert_eq!(error_code(&r), "FORBIDDEN", "only with the declaration");
    let d = data(
        app.as_user(&ana, SEND, json!({ "id": id, "a": true }))
            .await,
    );
    assert_eq!(d["submitChapter"]["publicationStatus"], "PUBLISHED");
    data(app.as_user(&ana, RENAME, json!({ "id": id })).await);
    let off = "mutation($id: ID!) { unpublishChapter(id: $id) { publicationStatus } }";
    let del = "mutation($id: ID!) { deleteChapter(id: $id) { id } }";

    // people paid for it: not from the group
    sqlx::query("UPDATE billing_settings SET sales_enabled = true")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE chapters SET held = true WHERE id = $1::uuid")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();
    for q in [off, del] {
        assert_eq!(
            error_code(&app.as_user(&ana, q, json!({ "id": id })).await),
            "CONFLICT"
        );
    }
    sqlx::query("UPDATE chapters SET held = false WHERE id = $1::uuid")
        .bind(&id)
        .execute(&app.pool)
        .await
        .unwrap();
    data(app.as_user(&ana, off, json!({ "id": id })).await);

    // suspended: what was scheduled doesn't go out
    let at = "2099-01-01T12:00:00Z";
    let d = data(
        app.as_user(&ana, SEND, json!({ "id": id, "a": true, "at": at }))
            .await,
    );
    assert!(d["submitChapter"]["scheduledAt"].is_string());
    let stop = json!({ "id": g, "s": "SUSPENDED", "n": "Sem autorização." });
    data(app.as_user(&admin, STATUS, stop).await);
    let q = "query($id: ID!) { chapter(id: $id) { scheduledAt } }";
    let d = data(app.as_user(&admin, q, json!({ "id": id })).await);
    assert_eq!(d["chapter"]["scheduledAt"], Value::Null);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_group_has_limits(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let (g, ana, id) = ready(&app, &admin).await;
    let r = app
        .as_user(&admin, LIMITS, json!({ "g": g, "t": false, "mb": 5 }))
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    let d = data(
        app.as_user(
            &admin,
            LIMITS,
            json!({ "g": g, "t": false, "mb": 100, "n": 2 }),
        )
        .await,
    );
    let limits = &d["setGroupLimits"]["limits"];
    assert_eq!(limits["chaptersToday"], 1);
    assert_eq!(limits["usedMegabytes"], 1);

    data(new_chapter(&app, &ana, Some(&g), 78.0).await);
    let r = new_chapter(&app, &ana, Some(&g), 79.0).await;
    assert_eq!(error_code(&r), "CONFLICT", "two a day");

    sqlx::query("UPDATE scan_groups SET max_bytes = 100")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(error_code(&add_page(&app, &ana, &id).await), "CONFLICT");
    // the team of the site is not stopped by it
    data(add_page(&app, &admin, &id).await);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_group_suggests_works(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let ana = app.register("ana").await;
    let g = new_group(&app, &admin, "Grupo A").await;
    let ask = "mutation($g: ID!, $t: String!, $l: String! = \"\") { suggestWork(id: $g, title: $t, link: $l) { id status } }";
    let r = app
        .as_user(&ana, ask, json!({ "g": g, "t": "Obra nova" }))
        .await;
    assert_eq!(error_code(&r), "FORBIDDEN");
    join(&app, &admin, &g, &ana, "ana", "MEMBER").await;
    let r = app
        .as_user(
            &ana,
            ask,
            json!({ "g": g, "t": "Obra nova", "l": "javascript:alert(1)" }),
        )
        .await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT");
    let mut ids = Vec::new();
    for t in ["Obra nova", "Outra"] {
        let d = data(app.as_user(&ana, ask, json!({ "g": g, "t": t })).await);
        ids.push(d["suggestWork"]["id"].as_str().unwrap().to_string());
    }
    let list = "{ workSuggestions { title group { name } } }";
    let d = data(app.as_user(&admin, list, json!({})).await);
    assert_eq!(d["workSuggestions"][0]["title"], "Obra nova");
    assert_eq!(
        error_code(&app.as_user(&ana, list, json!({})).await),
        "FORBIDDEN"
    );

    let answer = "mutation($id: ID!, $w: ID, $a: String! = \"\") { answerWorkSuggestion(id: $id, workId: $w, answer: $a) { status } }";
    let r = app.as_user(&admin, answer, json!({ "id": ids[1] })).await;
    assert_eq!(error_code(&r), "BAD_USER_INPUT", "a refusal says why");
    data(
        app.as_user(
            &admin,
            answer,
            json!({ "id": ids[1], "a": "Já licenciada." }),
        )
        .await,
    );
    data(
        app.as_user(&admin, answer, json!({ "id": ids[0], "w": WORK }))
            .await,
    );
    let r = app
        .as_user(&admin, answer, json!({ "id": ids[0], "w": WORK }))
        .await;
    assert_eq!(error_code(&r), "CONFLICT");
    // accepted: the group can work in it
    data(new_chapter(&app, &ana, Some(&g), 88.0).await);
    let n = notices(&app, &ana).await;
    let kinds: Vec<&str> = n
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"GROUP_WORK_ACCEPTED") && kinds.contains(&"GROUP_WORK_REFUSED"));
}

// ----- readers ----------------------------------------------------------------------

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn who_follows_a_group_hears_once(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let (g, ana, id) = ready(&app, &admin).await;
    let fan = app.register("fan").await;
    let follow = "mutation($g: ID!, $f: Boolean!) { followGroup(id: $g, follow: $f) { followerCount following } }";
    let r = app.gql(follow, json!({ "g": g, "f": true })).await;
    assert_eq!(error_code(&r), "UNAUTHENTICATED");
    for _ in 0..2 {
        let d = data(
            app.as_user(&fan, follow, json!({ "g": g, "f": true }))
                .await,
        );
        assert_eq!(
            d["followGroup"],
            json!({ "followerCount": 1, "following": true })
        );
    }
    // reads the work too: still one notice
    sqlx::query("INSERT INTO favorites (user_id, work_id) SELECT id, $1::uuid FROM users WHERE username = 'fan'")
        .bind(WORK)
        .execute(&app.pool)
        .await
        .unwrap();
    data(
        app.as_user(&ana, SEND, json!({ "id": id, "a": true }))
            .await,
    );
    data(
        app.as_user(&admin, REVIEW, json!({ "id": id, "a": true }))
            .await,
    );
    let n = notices(&app, &fan).await;
    assert_eq!(n.as_array().unwrap().len(), 1, "{n}");
    assert_eq!(n[0]["kind"], "NEW_CHAPTER");

    let mine = "{ groups(followed: true) { totalCount nodes { name } } }";
    let d = data(app.as_user(&fan, mine, json!({})).await);
    assert_eq!(d["groups"]["nodes"][0]["name"], "Grupo A");
    let d = data(app.as_user(&admin, mine, json!({})).await);
    assert_eq!(d["groups"]["totalCount"], 0);

    // only who chose to appears on the page
    let page = "query($g: ID!) { group(id: $g) { people { displayName role } team { username } stats { days { reads } } } }";
    let d = data(app.gql(page, json!({ "g": g })).await);
    assert_eq!(
        d["group"],
        json!({ "people": [], "team": null, "stats": null })
    );
    let show = "mutation($g: ID!) { showInGroup(id: $g, shown: true) }";
    data(app.as_user(&ana, show, json!({ "g": g })).await);
    let d = data(app.gql(page, json!({ "g": g })).await);
    assert_eq!(d["group"]["people"][0]["role"], "MEMBER");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_group_sees_what_is_read_of_its_chapters_only(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let (g, ana, id) = ready(&app, &admin).await;
    // someone else's chapter was read too
    sqlx::query("INSERT INTO reading_days (chapter_id, day, visitors, work_id, reads, finishes) \
         SELECT id, (now() AT TIME ZONE 'America/Sao_Paulo')::date, false, work_id, CASE WHEN id = $1::uuid THEN 3 ELSE 50 END, 1 \
         FROM chapters WHERE work_id = $2::uuid")
        .bind(&id)
        .bind(WORK)
        .execute(&app.pool)
        .await
        .unwrap();
    let q = "query($g: ID!) { group(id: $g) { stats(days: 7) { days { reads finishes } chapters { displayNumber reads } } } }";
    for who in [&ana, &admin] {
        let d = data(app.as_user(who, q, json!({ "g": g })).await);
        let s = &d["group"]["stats"];
        assert_eq!(s["days"].as_array().unwrap().len(), 7);
        assert_eq!(s["days"][6], json!({ "reads": 3, "finishes": 1 }));
        assert_eq!(
            s["chapters"],
            json!([{ "displayNumber": "77.5", "reads": 3 }])
        );
    }
    let other = app.register("outra").await;
    let d = data(app.as_user(&other, q, json!({ "g": g })).await);
    assert_eq!(d["group"]["stats"], Value::Null);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn readers_ask_for_a_group_when_it_is_open(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let ana = app.register("ana").await;
    let bia = app.register("bia").await;
    let ask = "mutation($n: String!) { requestGroup(name: $n, note: \"Traduzimos desde 2020.\") { id status } }";
    let r = app.as_user(&ana, ask, json!({ "n": "Lua Scan" })).await;
    assert_eq!(error_code(&r), "NOT_FOUND", "off until the panel opens it");
    let open = "mutation { openGroupRequests(open: true) }";
    assert_eq!(
        error_code(&app.as_user(&ana, open, json!({})).await),
        "FORBIDDEN"
    );
    data(app.as_user(&admin, open, json!({})).await);
    let d = data(app.gql("{ siteParts { groupRequests } }", json!({})).await);
    assert_eq!(d["siteParts"]["groupRequests"], true);

    data(app.as_user(&ana, ask, json!({ "n": "Lua Scan" })).await);
    let r = app.as_user(&ana, ask, json!({ "n": "Outra" })).await;
    assert_eq!(error_code(&r), "CONFLICT", "one at a time");
    data(app.as_user(&bia, ask, json!({ "n": "Lua Scan" })).await);
    let list = "{ groupRequests { id name username } waitingFromGroups { requests } }";
    assert_eq!(
        error_code(&app.as_user(&ana, list, json!({})).await),
        "FORBIDDEN"
    );
    let d = data(app.as_user(&admin, list, json!({})).await);
    assert_eq!(d["waitingFromGroups"]["requests"], 2);
    assert_eq!(d["groupRequests"][0]["username"], "ana");

    let answer = "mutation($id: ID!, $y: Boolean!, $a: String! = \"\") { answerGroupRequest(id: $id, accept: $y, answer: $a) { slug } }";
    let first = &d["groupRequests"][0]["id"];
    let second = &d["groupRequests"][1]["id"];
    let made = data(
        app.as_user(&admin, answer, json!({ "id": first, "y": true }))
            .await,
    );
    assert_eq!(made["answerGroupRequest"]["slug"], "lua-scan");
    let r = app
        .as_user(&admin, answer, json!({ "id": second, "y": true }))
        .await;
    assert_eq!(error_code(&r), "CONFLICT", "the name is taken");
    let no = json!({ "id": second, "y": false, "a": "Já existe um grupo com este nome." });
    data(app.as_user(&admin, answer, no).await);

    // who asked leads it, after turning on two steps
    let me = "{ me { groups { role joinedAt ready group { name } } } myGroupRequest { status } }";
    let d = data(app.as_user(&ana, me, json!({})).await);
    assert_eq!(d["me"]["groups"][0]["role"], "LEADER");
    assert_eq!(d["me"]["groups"][0]["ready"], false);
    assert_eq!(notices(&app, &ana).await[0]["kind"], "GROUP_CREATED");
    let n = notices(&app, &bia).await;
    assert_eq!(n[0]["kind"], "GROUP_REFUSED");
    assert_eq!(n[0]["subject"], "Lua Scan");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_group_can_be_reported(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let ana = app.register("ana").await;
    let g = new_group(&app, &admin, "Grupo A").await;
    let say = "mutation($g: ID!, $d: String!) { reportGroup(id: $g, reason: LINK, details: $d) }";
    for d in ["Leva a um vírus.", "O Discord leva a um vírus."] {
        data(app.as_user(&ana, say, json!({ "g": g, "d": d })).await);
    }
    let q = "{ groupReports { reason details group { name } } waitingFromGroups { reports } }";
    assert_eq!(
        error_code(&app.as_user(&ana, q, json!({})).await),
        "FORBIDDEN"
    );
    let d = data(app.as_user(&admin, q, json!({})).await);
    assert_eq!(d["waitingFromGroups"]["reports"], 1);
    assert_eq!(
        d["groupReports"],
        json!([{ "reason": "LINK", "details": "O Discord leva a um vírus.", "group": { "name": "Grupo A" } }])
    );
    let close = "mutation($g: ID!) { closeGroupReports(id: $g) }";
    data(app.as_user(&admin, close, json!({ "g": g })).await);
    let d = data(app.as_user(&admin, q, json!({})).await);
    assert_eq!(d["groupReports"], json!([]));
}

// ----- copyright -----------------------------------------------------------------------

const CLAIMED: &str = "INSERT INTO copyright_claims (id, claimant, email, role, holder, work_id, work_title, \
    chapter_ids, chapters, proof, status, due_at) \
    SELECT gen_random_uuid(), 'Editora', 'e@example.com', 'holder', 'Editora', w.id, w.title, ARRAY[$1::uuid], '77.5', 'prova', 'open', now() \
    FROM works w WHERE w.id = $2::uuid RETURNING id";
const TAKE: &str =
    "mutation($id: ID!) { decideCopyrightClaim(id: $id, takeDown: true, answer: \"\") { status } }";

async fn claimed(app: &TestApp, admin: &Session, chapter: &str) -> String {
    let id: uuid::Uuid = sqlx::query_scalar(CLAIMED)
        .bind(chapter)
        .bind(WORK)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    data(app.as_user(admin, TAKE, json!({ "id": id })).await);
    id.to_string()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn what_was_taken_down_is_not_sent_again(pool: PgPool) {
    let app = TestApp::seeded(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let (g, ana, id) = ready(&app, &admin).await;
    let lead = app.register("lia").await;
    join(&app, &admin, &g, &lead, "lia", "LEADER").await;
    data(
        app.as_user(&admin, LIMITS, json!({ "g": g, "t": true }))
            .await,
    );
    data(
        app.as_user(&ana, SEND, json!({ "id": id, "a": true }))
            .await,
    );

    let first = claimed(&app, &admin, &id).await;
    let n = notices(&app, &lead).await;
    assert_eq!(n[0]["kind"], "GROUP_TAKEN_DOWN");
    assert!(n[0]["subject"].as_str().unwrap().ends_with("· 77.5"));
    assert!(!n.to_string().contains("Editora"), "not who asked");

    // the same number, by any way
    let create = "mutation($w: ID!, $g: ID!, $l: String!) { createChapter(workId: $w, groupId: $g, input: { number: 77.5, language: $l }) { id } }";
    for lang in ["pt-BR", "en"] {
        let r = app
            .as_user(&ana, create, json!({ "w": WORK, "g": g, "l": lang }))
            .await;
        assert_eq!(error_code(&r), "CONFLICT", "{lang}");
    }
    let c = data(new_chapter(&app, &ana, Some(&g), 78.0).await);
    let other = c["createChapter"]["id"].as_str().unwrap().to_string();
    let renumber = "mutation($id: ID!) { updateChapter(id: $id, input: { number: 77.5, language: \"en\" }) { id } }";
    let r = app.as_user(&ana, renumber, json!({ "id": other })).await;
    assert_eq!(error_code(&r), "CONFLICT");
    for q in [
        RENAME,
        "mutation($id: ID!) { deleteChapter(id: $id) { id } }",
    ] {
        let r = app.as_user(&ana, q, json!({ "id": id })).await;
        assert_eq!(error_code(&r), "CONFLICT");
    }

    // one is not news to the team of the site; two are, until seen to
    let q = "query($g: ID!) { groupsTakenDownAgain { name takedowns } waitingFromGroups { reports } group(id: $g) { takedowns } }";
    let see = || app.as_user(&admin, q, json!({ "g": g }));
    let d = data(see().await);
    assert_eq!(d["waitingFromGroups"]["reports"], 0);
    assert_eq!(d["group"]["takedowns"], 1);
    data(add_page(&app, &ana, &other).await);
    data(
        app.as_user(&ana, SEND, json!({ "id": other, "a": true }))
            .await,
    );
    claimed(&app, &admin, &other).await;
    let d = data(see().await);
    assert_eq!(
        d["groupsTakenDownAgain"],
        json!([{ "name": "Grupo A", "takedowns": 2 }])
    );
    assert_eq!(d["waitingFromGroups"]["reports"], 1);
    let close = "mutation($g: ID!) { closeGroupReports(id: $g) }";
    data(app.as_user(&admin, close, json!({ "g": g })).await);
    assert_eq!(data(see().await)["waitingFromGroups"]["reports"], 0);

    // undone: it no longer counts
    let back = "mutation($id: ID!) { settleCopyrightClaim(id: $id, bringBack: true, answer: \"Autorização conferida.\") { status } }";
    data(app.as_user(&admin, back, json!({ "id": first })).await);
    assert_eq!(data(see().await)["group"]["takedowns"], 1);
    let d = data(
        app.gql(
            q.split(" groupsTakenDownAgain { name takedowns } waitingFromGroups { reports }")
                .collect::<String>()
                .as_str(),
            json!({ "g": g }),
        )
        .await,
    );
    assert_eq!(d["group"]["takedowns"], Value::Null);
}
