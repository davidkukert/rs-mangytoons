use api::{build_state, config::Config, serve, telemetry};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    let config = Config::from_env()?;
    telemetry::init(config.app_env);

    let command = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "serve".to_string());
    match command.as_str() {
        "serve" => serve(build_state(config).await?).await,
        other => anyhow::bail!("unknown command '{other}'. Available: serve"),
    }
}
