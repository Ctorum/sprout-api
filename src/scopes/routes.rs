use crate::AppState;
use crate::auth::extractors::{AuthUser, Workspace};
use crate::infra::schemas::{ApiResponse, AppResult};
use crate::scopes::enums::Scope;
use crate::scopes::schemas::{ScopeData, ScopeSummary};
use crate::scopes::services;
use axum::Router;
use axum::extract::State;
use axum::routing::get;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scopes", get(list))
        .route("/scopes/{scope}", get(show))
}

async fn list(_: AuthUser) -> AppResult<Vec<ScopeSummary>> {
    let scopes = Scope::ALL.map(|id| ScopeSummary { id }).into();
    Ok(ApiResponse::ok("Scopes retrieved", scopes))
}

async fn show(State(state): State<AppState>, workspace: Workspace) -> AppResult<ScopeData> {
    let data = services::scope_data(&state.db, &workspace.id, workspace.scope).await?;
    Ok(ApiResponse::ok("Scope retrieved", data))
}
