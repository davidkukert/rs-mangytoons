use anyhow::Context;
use api::{build_state, config::Config, connect_db, serve, telemetry};

const USAGE: &str = "usage: api [serve | migrate | migrate-down [VERSION] | seed | export-schema]";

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
            Ok(())
        }
        _ => anyhow::bail!("unknown command '{command}'. {USAGE}"),
    }
}
