use sprout_api::infra::database;
use sprout_api::seed::seed_demo;
use sprout_api::settings::Settings;
use sprout_api::{AppState, app};
use std::error::Error;
use std::net::SocketAddr;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let settings = Settings::from_env()?;
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "sprout_api=debug,tower_http=debug".into()),
        )
        .init();

    let db = database::connect(&settings.database_url).await?;
    if settings.seed_demo {
        seed_demo(&db)
            .await
            .map_err(|error| format!("seed failed: {error:?}"))?;
    }
    let listener = TcpListener::bind(("0.0.0.0", settings.port)).await?;
    tracing::info!("listening on {}", listener.local_addr()?);

    let service =
        app(AppState::new(db, settings)).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service).await?;
    Ok(())
}
