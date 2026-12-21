use anyhow::Context;
use api::{build_state, config::Config, connect_db, serve, telemetry};

const USAGE: &str = "usage: api [serve | migrate | migrate-down [VERSION] | seed | media-gc [DAYS] | export-schema]";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    if std::env::args().nth(1).as_deref() == Some("export-schema") {
        // Needs no configuration: prints the GraphQL SDL to stdout.
        print!("{}", graphql::sdl());
        return Ok(());
    }
    let config = Config::from_env()?;
    telemetry::init(config.app_env);

    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("serve");
    let db = connect_db(&config)?;

    match command {
        "serve" => serve(build_state(config, db).await?).await,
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
            application::seed::run(&db)
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            seed_admin(&db).await?;
            let email =
                std::env::var("SEED_ADMIN_EMAIL").unwrap_or_else(|_| "admin@example.local".into());
            let state = build_state(config, db).await?;
            let count = application::seed::sample_media(&state.app, &email)
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            println!("uploaded {count} sample images");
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
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            tracing::info!(removed, days, "media garbage collected");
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
        .map_err(|e| anyhow::anyhow!("{e}"))?;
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
