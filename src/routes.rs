use crate::auth::limiter::LoginLimiter;
use crate::infra::schemas::{ApiResponse, AppError, AppResult};
use crate::settings::Settings;
use crate::{accounts, auth, entries, goals, holdings, household, planning, scopes};
use axum::Router;
use axum::extract::State;
use axum::http::{Method, header};
use axum::routing::get;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub settings: Arc<Settings>,
    pub logins: Arc<LoginLimiter>,
}

impl AppState {
    pub fn new(db: PgPool, settings: Settings) -> Self {
        let logins = LoginLimiter::new(
            settings.login_max_attempts,
            Duration::from_secs(settings.login_window_seconds.into()),
        );
        Self {
            db,
            settings: Arc::new(settings),
            logins: Arc::new(logins),
        }
    }
}

pub fn app(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(state.settings.cors_origins.clone())
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
        .expose_headers([header::RETRY_AFTER]);

    Router::new()
        .route("/health", get(health))
        .merge(auth::routes::router())
        .merge(scopes::routes::router())
        .merge(goals::routes::router())
        .merge(entries::routes::router())
        .merge(holdings::routes::router())
        .merge(accounts::routes::router())
        .merge(household::routes::router())
        .merge(planning::routes::router())
        .fallback(|| async { AppError::NotFound })
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health(State(state): State<AppState>) -> AppResult<Value> {
    sqlx::query("SELECT 1").execute(&state.db).await?;
    Ok(ApiResponse::ok("Service healthy", json!({"status": "ok"})))
}
