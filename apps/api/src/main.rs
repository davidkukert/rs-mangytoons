// the merged resolvers of the schema nest deeper than the default
#![recursion_limit = "256"]

use anyhow::Context;
use api::{build_state, config::Config, connect_db, serve, telemetry};

const USAGE: &str = "usage: api [serve [--migrate] | migrate | migrate-down [VERSION] | seed | bootstrap-admin EMAIL | media-gc [DAYS] | media-variants | export-schema | generate-push-key | generate-two-factor-key | reset-two-factor EMAIL | healthcheck]";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    if std::env::args().nth(1).as_deref() == Some("export-schema") {
        // Needs no configuration: prints the GraphQL SDL to stdout.
        print!("{}", graphql::sdl());
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("generate-push-key") {
        // A line for the environment file; keep it secret.
        let key = infrastructure::push::generate_private_key().map_err(anyhow::Error::msg)?;
        println!("PUSH_PRIVATE_KEY={key}");
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("generate-two-factor-key") {
        println!(
            "TWO_FACTOR_KEY={}",
            infrastructure::two_factor::generate_key()
        );
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        // Container health probe: no configuration, database or shell needed.
        return healthcheck().await;
    }
    let config = Config::from_env()?;
    telemetry::init(config.app_env);

    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("serve");
    let db = connect_db(&config)?;

    match command {
        "serve" => {
            // For servers without a separate job for the migrations (Tifaploy).
            match args.get(1).map(String::as_str) {
                None => {}
                Some("--migrate") => {
                    infrastructure::db::migrate(&db)
                        .await
                        .context("migration failed")?;
                    tracing::info!("migrations applied");
                }
                Some(other) => anyhow::bail!("unknown option '{other}'. {USAGE}"),
            }
            serve(build_state(config, db).await?).await
        }
        "migrate" => {
            infrastructure::db::migrate(&db)
                .await
                .context("migration failed")?;
            tracing::info!("migrations applied");
            Ok(())
        }
        "migrate-down" => {
            anyhow::ensure!(
                !config.app_env.is_production(),
                "migrate-down is disabled in production; restore from backup instead"
            );
            let target: i64 = args.get(1).map(|v| v.parse()).transpose()?.unwrap_or(0);
            infrastructure::db::migrate_down(&db, target)
                .await
                .context("revert failed")?;
            tracing::info!(target, "migrations reverted");
            Ok(())
        }
        "seed" => {
            anyhow::ensure!(
                !config.app_env.is_production(),
                "seed is disabled in production"
            );
            infrastructure::db::migrate(&db)
                .await
                .context("migration failed")?;
            application::seed::run(&db).await.map_err(app_err)?;
            seed_admin(&db).await?;
            let email =
                std::env::var("SEED_ADMIN_EMAIL").unwrap_or_else(|_| "admin@example.local".into());
            let state = build_state(config, db).await?;
            let count = application::seed::sample_media(&state.app, &email)
                .await
                .map_err(app_err)?;
            println!("uploaded {count} sample images");
            Ok(())
        }
        "bootstrap-admin" => {
            // Creates the first administrator (also in production). The
            // password comes from ADMIN_PASSWORD or is generated and printed once.
            let email = args
                .get(1)
                .context("usage: api bootstrap-admin EMAIL")?
                .clone();
            let password = std::env::var("ADMIN_PASSWORD")
                .ok()
                .filter(|p| !p.is_empty());
            let admin = application::seed::ensure_admin(&db, &email, password.as_deref())
                .await
                .map_err(app_err)?;
            match (admin.created, admin.generated_password) {
                (false, _) => println!("account {} already exists; nothing changed", admin.email),
                (true, Some(pw)) => {
                    println!("created administrator {} with password: {pw}", admin.email);
                    println!("(store it now and change it after the first sign-in)");
                }
                (true, None) => println!("created administrator {}", admin.email),
            }
            Ok(())
        }
        "reset-two-factor" => {
            // For the only administrator, without phone nor recovery codes.
            let email = args
                .get(1)
                .context("usage: api reset-two-factor EMAIL")?
                .clone();
            let state = build_state(config, db).await?;
            state
                .app
                .reset_two_factor_by_email(&email)
                .await
                .map_err(app_err)?;
            println!("two-step sign-in is off for {email}; its sessions ended");
            Ok(())
        }
        "media-gc" => {
            let days: i32 = args.get(1).map(|v| v.parse()).transpose()?.unwrap_or(7);
            anyhow::ensure!(days >= 1, "retention must be at least one day");
            let state = build_state(config, db).await?;
            let removed = state
                .app
                .collect_media_garbage(days)
                .await
                .map_err(app_err)?;
            tracing::info!(removed, days, "media garbage collected");
            Ok(())
        }
        "media-variants" => {
            // Makes the smaller copies of covers and pages uploaded before they existed.
            let state = build_state(config, db).await?;
            let covers = state.app.backfill_cover_variants().await.map_err(app_err)?;
            let pages = state.app.backfill_page_copies().await.map_err(app_err)?;
            tracing::info!(covers, pages, "copies created");
            Ok(())
        }
        _ => anyhow::bail!("unknown command '{command}'. {USAGE}"),
    }
}

/// Creates the development administrator. A generated password is printed
/// once to stdout (never to the log).
async fn seed_admin(db: &infrastructure::Db) -> anyhow::Result<()> {
    let email = std::env::var("SEED_ADMIN_EMAIL").unwrap_or_else(|_| "admin@example.local".into());
    let password = std::env::var("SEED_ADMIN_PASSWORD").ok();
    let admin = application::seed::ensure_admin(db, &email, password.as_deref())
        .await
        .map_err(app_err)?;
    if !admin.created {
        println!("admin account {} already exists", admin.email);
    } else if let Some(pw) = admin.generated_password {
        println!(
            "created admin account {} with generated password: {pw}",
            admin.email
        );
        println!("(store it now; it will not be shown again)");
    } else {
        println!(
            "created admin account {} (password from SEED_ADMIN_PASSWORD)",
            admin.email
        );
    }
    Ok(())
}

/// `GET /health` on the local port; exit code 0 when the API answers 200.
async fn healthcheck() -> anyhow::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let port: u16 = std::env::var("API_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8787);
    let probe = async {
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        stream
            .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await?;
        let mut buf = vec![0u8; 64];
        let n = stream.read(&mut buf).await?;
        anyhow::Ok(String::from_utf8_lossy(&buf[..n]).into_owned())
    };
    let head = tokio::time::timeout(std::time::Duration::from_secs(3), probe)
        .await
        .context("health check timed out")??;
    anyhow::ensure!(
        head.starts_with("HTTP/1.1 200"),
        "unhealthy: {}",
        head.lines().next().unwrap_or("")
    );
    Ok(())
}

/// CLI rendering of application errors: validation failures name the field
/// and the rule (e.g. "password: must have at least 10 characters").
fn app_err(e: application::AppError) -> anyhow::Error {
    match e {
        application::AppError::Validation(fields) => anyhow::anyhow!(
            "validation failed: {}",
            fields
                .iter()
                .map(|f| format!("{}: {}", f.field, f.message))
                .collect::<Vec<_>>()
                .join("; ")
        ),
        other => anyhow::anyhow!("{other}"),
    }
}
