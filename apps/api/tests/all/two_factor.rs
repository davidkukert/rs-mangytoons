//! Sign-in in two steps, the panel that asks for it, and the warnings about
//! new devices.

use crate::common::{data, error_code, test_config_with, Session, TestApp, PASSWORD};
use chrono::Utc;
use infrastructure::two_factor;
use serde_json::{json, Value};
use sqlx::PgPool;

const START: &str = "mutation($p: String!) { startTwoFactor(password: $p) { secret uri } }";
const CONFIRM: &str = "mutation($c: String!) { confirmTwoFactor(code: $c) }";
const DISABLE: &str =
    "mutation($p: String!, $c: String!) { disableTwoFactor(password: $p, code: $c) }";
const RENEW: &str =
    "mutation($p: String!, $c: String!) { renewRecoveryCodes(password: $p, code: $c) }";
const STATUS: &str = "{ myTwoFactor { available enabled recoveryCodesLeft required } }";
const FOR_STAFF: &str = "mutation($e: Boolean!) { setTwoFactorForStaff(enabled: $e) { twoFactorForStaff staffWithoutTwoFactor } }";
const RESET: &str = "mutation($u: ID!) { resetUserTwoFactor(userId: $u) }";

fn from_base32(s: &str) -> Vec<u8> {
    let bits: String = s
        .bytes()
        .map(|b| {
            let v = if b.is_ascii_digit() {
                b - b'2' + 26
            } else {
                b - b'A'
            };
            format!("{v:05b}")
        })
        .collect();
    bits.as_bytes()
        .chunks(8)
        .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 2).unwrap())
        .collect()
}

/// The code of now, or of a neighbour step.
fn code(secret: &[u8], steps: i64) -> String {
    two_factor::code(secret, Utc::now().timestamp() + 30 * steps)
}

/// Turns it on with the code of the step before, so that the one of now is
/// still good. Returns the secret and the recovery codes.
async fn turn_on(app: &TestApp, s: &Session) -> (Vec<u8>, Vec<String>) {
    let d = data(app.as_user(s, START, json!({ "p": PASSWORD })).await);
    let secret = from_base32(d["startTwoFactor"]["secret"].as_str().unwrap());
    let d = data(
        app.as_user(s, CONFIRM, json!({ "c": code(&secret, -1) }))
            .await,
    );
    let codes = serde_json::from_value(d["confirmTwoFactor"].clone()).unwrap();
    (secret, codes)
}

async fn sign_in(app: &TestApp, login: &str, code: Option<&str>, device: Option<&str>) -> Value {
    app.gql(
        "mutation($i: LoginInput!) { login(input: $i) { accessToken refreshToken user { id permissions needsTwoFactor } } }",
        json!({ "i": { "login": login, "password": PASSWORD, "code": code, "device": device } }),
    )
    .await
}

fn session(res: Value) -> Session {
    let l = data(res)["login"].clone();
    Session {
        user_id: l["user"]["id"].as_str().unwrap().into(),
        access: l["accessToken"].as_str().unwrap().into(),
        refresh: l["refreshToken"].as_str().unwrap().into(),
    }
}

/// Warnings go out on the side: waits until there are `n`.
async fn subjects(app: &TestApp, n: usize) -> Vec<String> {
    for _ in 0..100 {
        if app.mailer.sent().len() >= n {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    app.mailer.sent().into_iter().map(|m| m.subject).collect()
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn signing_in_takes_the_password_and_a_code(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let ana = app.register("ana1").await;
    let elsewhere = session(app.login("ana1", PASSWORD).await);

    // the password again, and a code that works, before anything changes
    assert_eq!(
        error_code(
            &app.as_user(&ana, START, json!({ "p": "outra-senha-1" }))
                .await
        ),
        "BAD_USER_INPUT"
    );
    let d = data(app.as_user(&ana, START, json!({ "p": PASSWORD })).await);
    let uri = d["startTwoFactor"]["uri"].as_str().unwrap();
    assert!(
        uri.starts_with("otpauth://totp/Mangytoons:ana1?secret="),
        "{uri}"
    );
    assert_eq!(
        error_code(&app.as_user(&ana, CONFIRM, json!({ "c": "000" })).await),
        "BAD_USER_INPUT"
    );
    data(app.login("ana1", PASSWORD).await);

    let (secret, codes) = turn_on(&app, &ana).await;
    assert_eq!(codes.len(), 10);
    let me = "{ me { id twoFactorEnabled } }";
    assert_eq!(
        data(app.as_user(&ana, me, json!({})).await)["me"]["twoFactorEnabled"],
        true
    );
    assert_eq!(
        error_code(&app.as_user(&elsewhere, me, json!({})).await),
        "UNAUTHENTICATED",
        "the other sessions ended"
    );
    // the secret isn't readable in the database
    let sealed: Vec<u8> = sqlx::query_scalar("SELECT secret FROM two_factor")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(!sealed.windows(secret.len()).any(|w| w == secret));
    assert_eq!(
        error_code(&app.as_user(&ana, START, json!({ "p": PASSWORD })).await),
        "CONFLICT"
    );

    // only after the right password does it say that a code is missing
    assert_eq!(
        error_code(&app.login("ana1", "errada-123456").await),
        "BAD_USER_INPUT"
    );
    assert_eq!(
        error_code(&app.login("ana1", PASSWORD).await),
        "TWO_FACTOR_REQUIRED"
    );
    assert_eq!(
        error_code(&sign_in(&app, "ana1", Some("12345"), None).await),
        "BAD_USER_INPUT"
    );
    let now = code(&secret, 0);
    data(sign_in(&app, "ana1", Some(&now), None).await);
    assert_eq!(
        error_code(&sign_in(&app, "ana1", Some(&now), None).await),
        "BAD_USER_INPUT",
        "each code works once"
    );

    // a recovery code too, typed anyhow, and once
    let typed = codes[0].to_lowercase().replace('-', " ");
    data(sign_in(&app, "ana1", Some(&typed), None).await);
    assert_eq!(
        error_code(&sign_in(&app, "ana1", Some(&codes[0]), None).await),
        "BAD_USER_INPUT"
    );
    let left = data(app.as_user(&ana, STATUS, json!({})).await);
    assert_eq!(
        left["myTwoFactor"],
        json!({ "available": true, "enabled": true, "recoveryCodesLeft": 9, "required": false })
    );

    // new codes replace the old; turning off asks for both steps
    let d = data(
        app.as_user(&ana, RENEW, json!({ "p": PASSWORD, "c": codes[1] }))
            .await,
    );
    let fresh = d["renewRecoveryCodes"][0].as_str().unwrap().to_string();
    for (p, c) in [(PASSWORD, codes[2].as_str()), (PASSWORD, ""), ("x", &fresh)] {
        assert_eq!(
            error_code(&app.as_user(&ana, DISABLE, json!({ "p": p, "c": c })).await),
            "BAD_USER_INPUT"
        );
    }
    data(
        app.as_user(&ana, DISABLE, json!({ "p": PASSWORD, "c": fresh }))
            .await,
    );
    data(app.login("ana1", PASSWORD).await);
    let sent = subjects(&app, 2).await;
    assert_eq!(
        sent,
        [
            "Verificação em duas etapas ligada",
            "Verificação em duas etapas desligada"
        ]
    );
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn guessing_codes_stops_soon(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let ana = app.register("ana1").await;
    turn_on(&app, &ana).await;
    let mut last = String::new();
    for i in 0..12 {
        // by e-mail and by name: the account is the same
        let login = if i % 2 == 0 {
            "ana1"
        } else {
            "ana1@example.com"
        };
        last = error_code(&sign_in(&app, login, Some("12345"), None).await);
    }
    assert_eq!(last, "RATE_LIMITED");
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn the_panel_can_ask_for_the_second_step(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = app.user_with_role("chefe", "admin").await;
    let editor = app.user_with_role("editora", "editor").await;
    let ana = app.register("ana1").await;

    assert_eq!(
        error_code(&app.as_user(&editor, FOR_STAFF, json!({ "e": true })).await),
        "FORBIDDEN"
    );
    assert_eq!(
        error_code(&app.as_user(&admin, FOR_STAFF, json!({ "e": true })).await),
        "CONFLICT",
        "their own first"
    );
    let (secret, _) = turn_on(&app, &admin).await;
    let d = data(app.as_user(&admin, FOR_STAFF, json!({ "e": true })).await);
    assert_eq!(
        d["setTwoFactorForStaff"],
        json!({ "twoFactorForStaff": true, "staffWithoutTwoFactor": 1 })
    );
    assert_eq!(
        error_code(
            &app.as_user(
                &admin,
                DISABLE,
                json!({ "p": PASSWORD, "c": code(&secret, 0) })
            )
            .await
        ),
        "CONFLICT"
    );

    // the session that was open loses the panel at once, until it's on
    let me = "{ me { permissions needsTwoFactor } }";
    assert_eq!(
        data(app.as_user(&editor, me, json!({})).await)["me"],
        json!({ "permissions": [], "needsTwoFactor": true })
    );
    let refused = "mutation { unpublishWork(id: \"0193f000-0000-7000-8000-000000000501\") { id } }";
    assert_eq!(
        error_code(&app.as_user(&editor, refused, json!({})).await),
        "FORBIDDEN"
    );
    turn_on(&app, &editor).await;
    let d = data(app.as_user(&editor, me, json!({})).await);
    assert_eq!(d["me"]["needsTwoFactor"], false);
    assert!(d["me"]["permissions"].to_string().contains("works.publish"));
    // readers have nothing to do with it
    assert_eq!(
        data(app.as_user(&ana, me, json!({})).await)["me"]["needsTwoFactor"],
        false
    );

    // someone lost the phone: who manages the team turns it off for them
    let target = json!({ "u": editor.user_id });
    assert_eq!(
        error_code(&app.as_user(&ana, RESET, target.clone()).await),
        "FORBIDDEN"
    );
    assert_eq!(
        error_code(
            &app.as_user(&admin, RESET, json!({ "u": admin.user_id }))
                .await
        ),
        "CONFLICT"
    );
    data(app.as_user(&admin, RESET, target.clone()).await);
    assert_eq!(
        error_code(&app.as_user(&editor, me, json!({})).await),
        "UNAUTHENTICATED"
    );
    let back = data(sign_in(&app, "editora", None, None).await);
    assert_eq!(back["login"]["user"]["needsTwoFactor"], true);
    assert_eq!(
        error_code(&app.as_user(&admin, RESET, target).await),
        "CONFLICT"
    );

    // the way out of the only administrator
    app.app
        .reset_two_factor_by_email("CHEFE@example.com")
        .await
        .unwrap();
    data(sign_in(&app, "chefe", None, None).await);
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_logs WHERE action IN ('user.two_factor_reset', 'site.two_factor_for_staff')",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited, 3);
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn a_new_device_is_told_by_email(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let ana = app.register("ana1").await;
    // the same browser as before
    data(app.login("ana1", PASSWORD).await);
    // an app that starts to name the device: unknown until now
    data(sign_in(&app, "ana1", None, Some("aparelho-1")).await);
    data(sign_in(&app, "ana1", None, Some("aparelho-1")).await);
    data(sign_in(&app, "ana1", None, Some("aparelho-2")).await);
    let new = "Entrada em um aparelho novo";
    assert_eq!(subjects(&app, 2).await, [new, new]);
    let body = app.mailer.sent()[0].body.clone();
    assert!(body.contains("horário de Brasília") && body.contains("/perfil"));

    // accounts from before this list: their old sessions tell the browser
    sqlx::query("DELETE FROM known_devices")
        .execute(&app.pool)
        .await
        .unwrap();
    data(sign_in(&app, "ana1", None, Some("aparelho-3")).await);
    data(sign_in(&app, "ana1", None, Some("aparelho-4")).await);
    assert_eq!(subjects(&app, 3).await.len(), 3);

    let copy = data(app.as_user(&ana, "{ myData }", json!({})).await).to_string();
    assert!(copy.contains("aparelhos_conhecidos") && copy.contains("new_device"));
}

#[sqlx::test(migrator = "infrastructure::MIGRATOR")]
async fn without_the_key_nobody_turns_it_on(pool: PgPool) {
    let app = TestApp::with_config(pool, test_config_with(&[("TWO_FACTOR_KEY", "")])).await;
    let ana = app.register("ana1").await;
    let d = data(app.as_user(&ana, STATUS, json!({})).await);
    assert_eq!(d["myTwoFactor"]["available"], false);
    assert_eq!(
        error_code(&app.as_user(&ana, START, json!({ "p": PASSWORD })).await),
        "CONFLICT"
    );
}
