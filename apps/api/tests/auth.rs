//! Authentication, sessions, password reset and authorization.

mod common;

use common::{data, error_code, session_from, TestApp, PASSWORD};
use serde_json::json;
use sqlx::PgPool;

const ME: &str = "{ me { id username email roles permissions } }";

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn register_login_and_me(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let s = app.register("alice").await;

    let me = data(app.as_user(&s, ME, json!({})).await);
    assert_eq!(me["me"]["username"], "alice");
    assert_eq!(me["me"]["roles"], json!(["reader"]));
    assert_eq!(me["me"]["permissions"], json!([]));

    // password is stored hashed
    let hash: String =
        sqlx::query_scalar("SELECT password_hash FROM users WHERE username = 'alice'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(hash.starts_with("$argon2id$") && !hash.contains(PASSWORD));

    // login by e-mail and by username
    data(app.login("alice@example.com", PASSWORD).await);
    data(app.login("ALICE", PASSWORD).await);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn registration_validates_and_rejects_duplicates(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.register("bob").await;
    let q = "mutation($i: RegisterInputGql!) { register(input: $i) { accessToken } }";

    let res = app.gql(q, json!({ "i": { "email": "BOB@example.com", "username": "bob2", "password": PASSWORD } })).await;
    assert_eq!(error_code(&res), "CONFLICT");

    let res = app
        .gql(
            q,
            json!({ "i": { "email": "x@example.com", "username": "b", "password": "short" } }),
        )
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");
    let fields: Vec<&str> = res["errors"][0]["extensions"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["field"].as_str().unwrap())
        .collect();
    assert!(fields.contains(&"username") && fields.contains(&"password"));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn wrong_password_is_generic_and_logged(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    app.register("carol").await;
    let wrong = app.login("carol", "nope-nope-123").await;
    let unknown = app.login("nobody", "nope-nope-123").await;
    assert_eq!(error_code(&wrong), "BAD_USER_INPUT");
    assert_eq!(
        wrong["errors"][0]["message"],
        unknown["errors"][0]["message"]
    );

    let failed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM security_events WHERE kind = 'login_failed'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(failed, 2);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn login_is_rate_limited(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.register("dave").await;
    for _ in 0..10 {
        app.login("dave", "wrong-password-1").await;
    }
    let res = app.login("dave", PASSWORD).await;
    assert_eq!(error_code(&res), "RATE_LIMITED");
    assert!(
        res["errors"][0]["extensions"]["retryAfter"]
            .as_u64()
            .unwrap()
            > 0
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn refresh_rotates_tokens_and_logout_invalidates(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let s = app.register("erin").await;
    let q = "mutation($t: String!) { refreshToken(refreshToken: $t) { accessToken refreshToken user { id } } }";

    let rotated = session_from(&data(app.gql(q, json!({ "t": s.refresh })).await)["refreshToken"]);
    assert_ne!(rotated.access, s.access);
    // old refresh token no longer works
    assert_eq!(
        error_code(&app.gql(q, json!({ "t": s.refresh })).await),
        "UNAUTHENTICATED"
    );
    // old access token no longer works
    let res = app.as_user(&s, ME, json!({})).await;
    assert_eq!(error_code(&res), "UNAUTHENTICATED");
    assert_eq!(res["errors"][0]["extensions"]["reason"], "TOKEN_INVALID");

    data(app.as_user(&rotated, ME, json!({})).await);
    assert_eq!(
        data(
            app.as_user(&rotated, "mutation { logout }", json!({}))
                .await
        )["logout"],
        true
    );
    assert_eq!(
        error_code(&app.as_user(&rotated, ME, json!({})).await),
        "UNAUTHENTICATED"
    );
    assert_eq!(
        error_code(&app.gql(q, json!({ "t": rotated.refresh })).await),
        "UNAUTHENTICATED"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn reused_refresh_token_revokes_the_session(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let s = app.register("reuse").await;
    let other = session_from(&data(app.login("reuse", PASSWORD).await)["login"]);
    let q = "mutation($t: String!) { refreshToken(refreshToken: $t) { accessToken refreshToken user { id } } }";
    let rotated = session_from(&data(app.gql(q, json!({ "t": s.refresh })).await)["refreshToken"]);

    // within the grace window (two tabs renewing at once): rejected, nothing revoked
    assert_eq!(
        error_code(&app.gql(q, json!({ "t": s.refresh })).await),
        "UNAUTHENTICATED"
    );
    data(app.as_user(&rotated, ME, json!({})).await);

    // later, the old token means someone else has it: the whole session goes
    sqlx::query("UPDATE session_refresh_history SET retired_at = now() - interval '1 minute'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        error_code(&app.gql(q, json!({ "t": s.refresh })).await),
        "UNAUTHENTICATED"
    );
    assert_eq!(
        error_code(&app.as_user(&rotated, ME, json!({})).await),
        "UNAUTHENTICATED"
    );
    assert_eq!(
        error_code(&app.gql(q, json!({ "t": rotated.refresh })).await),
        "UNAUTHENTICATED"
    );
    // other sessions of the account keep working
    data(app.as_user(&other, ME, json!({})).await);

    let events: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM security_events WHERE kind = 'refresh_token_reused'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(events, 1);
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_logs WHERE action = 'session.refresh_reused' AND entity_type = 'user'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited, 1);

    // presenting it again does not repeat the revocation or the records
    app.gql(q, json!({ "t": s.refresh })).await;
    let events: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM security_events WHERE kind = 'refresh_token_reused'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(events, 1);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn expired_access_token_reports_reason(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let s = app.register("frank").await;
    sqlx::query("UPDATE sessions SET access_expires_at = now() - interval '1 minute'")
        .execute(&pool)
        .await
        .unwrap();
    let res = app.as_user(&s, ME, json!({})).await;
    assert_eq!(res["errors"][0]["extensions"]["reason"], "TOKEN_EXPIRED");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn sessions_list_and_logout_all(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = app.register("gina").await;
    let b = session_from(&data(app.login("gina", PASSWORD).await)["login"]);

    let d = data(
        app.as_user(&a, "{ mySessions { id current } }", json!({}))
            .await,
    );
    let sessions = d["mySessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions.iter().filter(|s| s["current"] == true).count(), 1);

    assert_eq!(
        data(app.as_user(&b, "mutation { logoutAll }", json!({})).await)["logoutAll"],
        2
    );
    assert_eq!(
        error_code(&app.as_user(&a, ME, json!({})).await),
        "UNAUTHENTICATED"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn password_reset_flow_is_single_use(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let s = app.register("hana").await;
    let req = "mutation($e: String!) { requestPasswordReset(email: $e) }";

    // unknown e-mail: same answer, no message
    assert_eq!(
        data(app.gql(req, json!({ "e": "ghost@example.com" })).await)["requestPasswordReset"],
        true
    );
    assert!(app.mailer.sent().is_empty());

    data(app.gql(req, json!({ "e": "hana@example.com" })).await);
    let sent = app.mailer.sent();
    assert_eq!(sent.len(), 1);
    let token = sent[0]
        .body
        .split("token=")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();

    let reset = "mutation($t: String!, $p: String!) { resetPassword(token: $t, newPassword: $p) }";
    data(
        app.gql(reset, json!({ "t": token, "p": "brand-new-pass-9" }))
            .await,
    );
    // token cannot be reused
    assert_eq!(
        error_code(
            &app.gql(reset, json!({ "t": token, "p": "another-pass-77" }))
                .await
        ),
        "BAD_USER_INPUT"
    );
    // existing sessions were revoked; new password works, old does not
    assert_eq!(
        error_code(&app.as_user(&s, ME, json!({})).await),
        "UNAUTHENTICATED"
    );
    data(app.login("hana", "brand-new-pass-9").await);
    assert_eq!(
        error_code(&app.login("hana", PASSWORD).await),
        "BAD_USER_INPUT"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn change_password_keeps_current_session_only(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = app.register("ivan").await;
    let b = session_from(&data(app.login("ivan", PASSWORD).await)["login"]);
    let q = "mutation($c: String!, $n: String!) { changePassword(currentPassword: $c, newPassword: $n) }";
    assert_eq!(
        error_code(
            &app.as_user(&a, q, json!({ "c": "wrong-one-111", "n": "new-pass-1234" }))
                .await
        ),
        "BAD_USER_INPUT"
    );
    data(
        app.as_user(&a, q, json!({ "c": PASSWORD, "n": "new-pass-1234" }))
            .await,
    );
    data(app.as_user(&a, ME, json!({})).await);
    assert_eq!(
        error_code(&app.as_user(&b, ME, json!({})).await),
        "UNAUTHENTICATED"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn update_profile_validates_preferences(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let s = app.register("judy").await;
    let q = "mutation($i: UpdateProfileInput!) { updateProfile(input: $i) { displayName preferences } }";
    let d = data(
        app.as_user(
            &s,
            q,
            json!({ "i": { "displayName": "Judy", "preferences": { "theme": "sepia" } } }),
        )
        .await,
    );
    assert_eq!(d["updateProfile"]["preferences"]["theme"], "sepia");
    let res = app
        .as_user(&s, q, json!({ "i": { "preferences": [1, 2] } }))
        .await;
    assert_eq!(error_code(&res), "BAD_USER_INPUT");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn tokens_are_not_stored_in_plain_text(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let s = app.register("kim").await;
    let found: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sessions WHERE encode(access_token_hash, 'escape') LIKE '%' || $1 || '%'",
    )
    .bind(&s.access[4..20])
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(found, 0);
    let events: String = sqlx::query_scalar(
        "SELECT coalesce(string_agg(details::text, ''), '') FROM security_events",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!events.contains(&s.access) && !events.contains(PASSWORD));
}

// ----- authorization --------------------------------------------------------

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn admin_operations_require_permissions(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let reader = app.register("reader1").await;
    let target = app.register("target1").await;

    let users = "{ users { totalCount } }";
    assert_eq!(
        error_code(&app.gql(users, json!({})).await),
        "UNAUTHENTICATED"
    );
    assert_eq!(
        error_code(&app.as_user(&reader, users, json!({})).await),
        "FORBIDDEN"
    );
    assert_eq!(
        error_code(
            &app.as_user(&reader, "{ auditLogs { totalCount } }", json!({}))
                .await
        ),
        "FORBIDDEN"
    );

    let suspend =
        "mutation($u: ID!) { updateUserStatus(userId: $u, status: SUSPENDED) { status } }";
    assert_eq!(
        error_code(
            &app.as_user(&reader, suspend, json!({ "u": target.user_id }))
                .await
        ),
        "FORBIDDEN"
    );
    let assign = "mutation($u: ID!) { assignRole(userId: $u, role: \"admin\") { roles } }";
    assert_eq!(
        error_code(
            &app.as_user(&reader, assign, json!({ "u": reader.user_id }))
                .await
        ),
        "FORBIDDEN",
        "privilege escalation must be blocked"
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn moderator_suspends_reader_and_it_is_audited(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let moderator = app.user_with_role("mod1", "moderator").await;
    let admin = app.user_with_role("admin1", "admin").await;
    let target = app.register("target2").await;

    let suspend = "mutation($u: ID!) { updateUserStatus(userId: $u, status: SUSPENDED, reason: \"spam\") { status } }";
    let d = data(
        app.as_user(&moderator, suspend, json!({ "u": target.user_id }))
            .await,
    );
    assert_eq!(d["updateUserStatus"]["status"], "SUSPENDED");

    // suspended user: sessions revoked and login blocked
    assert_eq!(
        error_code(&app.as_user(&target, ME, json!({})).await),
        "UNAUTHENTICATED"
    );
    assert_eq!(
        error_code(&app.login("target2", PASSWORD).await),
        "FORBIDDEN"
    );

    // moderators cannot act on administrators
    assert_eq!(
        error_code(
            &app.as_user(&moderator, suspend, json!({ "u": admin.user_id }))
                .await
        ),
        "FORBIDDEN"
    );

    let logs = data(
        app.as_user(
            &moderator,
            "{ auditLogs(filter: { entityType: \"user\" }) { totalCount nodes { action entityId changes actor { username } } } }",
            json!({}),
        )
        .await,
    );
    let entry = &logs["auditLogs"]["nodes"][0];
    assert_eq!(entry["action"], "user.status_changed");
    assert_eq!(entry["entityId"], target.user_id.as_str());
    assert_eq!(entry["actor"]["username"], "mod1");
    assert_eq!(entry["changes"]["status"]["after"], "suspended");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn admin_manages_roles(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = app.user_with_role("root", "admin").await;
    let user = app.register("worker").await;

    let create = "mutation { createRole(key: \"uploader\", input: { name: \"Uploader\", permissions: [\"media.upload\", \"admin.access\"] }) { id key permissions } }";
    let role = data(app.as_user(&admin, create, json!({})).await)["createRole"].clone();
    assert_eq!(role["permissions"], json!(["admin.access", "media.upload"]));

    let bad = "mutation { createRole(key: \"bad\", input: { name: \"Bad\", permissions: [\"nope.nope\"] }) { id } }";
    assert_eq!(
        error_code(&app.as_user(&admin, bad, json!({})).await),
        "BAD_USER_INPUT"
    );

    let assign =
        "mutation($u: ID!) { assignRole(userId: $u, role: \"uploader\") { roles permissions } }";
    let d = data(
        app.as_user(&admin, assign, json!({ "u": user.user_id }))
            .await,
    );
    assert!(d["assignRole"]["permissions"]
        .as_array()
        .unwrap()
        .contains(&json!("media.upload")));
    // the user's existing token immediately reflects new permissions
    let me = data(app.as_user(&user, ME, json!({})).await);
    assert!(me["me"]["permissions"]
        .as_array()
        .unwrap()
        .contains(&json!("media.upload")));

    // last admin cannot be removed
    let remove = "mutation($u: ID!) { removeRole(userId: $u, role: \"admin\") { roles } }";
    assert_eq!(
        error_code(
            &app.as_user(&admin, remove, json!({ "u": admin.user_id }))
                .await
        ),
        "CONFLICT"
    );

    // system roles cannot be deleted
    let roles = data(
        app.as_user(
            &admin,
            "{ roles { id key isSystem } permissions { key } }",
            json!({}),
        )
        .await,
    );
    let sys = roles["roles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "reader")
        .unwrap();
    let del = "mutation($id: ID!) { deleteRole(id: $id) }";
    assert_eq!(
        error_code(&app.as_user(&admin, del, json!({ "id": sys["id"] })).await),
        "CONFLICT"
    );
    assert_eq!(
        data(app.as_user(&admin, del, json!({ "id": role["id"] })).await)["deleteRole"],
        true
    );
    assert_eq!(roles["permissions"].as_array().unwrap().len(), 15);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn user_list_and_detail_for_admins(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = app.user_with_role("boss", "admin").await;
    app.register("leo").await;
    app.register("lia").await;
    let d = data(
        app.as_user(
            &admin,
            "{ users(filter: { search: \"li\" }) { totalCount nodes { username roles sessions { id } } } }",
            json!({}),
        )
        .await,
    );
    assert_eq!(d["users"]["totalCount"], 1);
    assert_eq!(d["users"]["nodes"][0]["roles"], json!(["reader"]));
    assert_eq!(
        d["users"]["nodes"][0]["sessions"].as_array().unwrap().len(),
        1
    );
}
