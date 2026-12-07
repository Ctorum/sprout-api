use crate::AppState;
use crate::auth::extractors::Workspace;
use crate::infra::models::today;
use crate::infra::schemas::{ApiResponse, AppResult};
use crate::planning::schemas::{FlowWindow, Plan};
use crate::planning::services;
use crate::{entries, goals, scopes};
use axum::Router;
use axum::extract::State;
use axum::routing::get;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scopes/{scope}/plan", get(plan))
        .route("/scopes/{scope}/flow", get(flow))
}

async fn plan(State(state): State<AppState>, workspace: Workspace) -> AppResult<Plan> {
    let cashflow = scopes::services::cashflow(&state.db, &workspace.id).await?;
    let goals = goals::services::list(&state.db, &workspace.id).await?;
    let plan = services::plan(cashflow.income - cashflow.expenses, goals);
    Ok(ApiResponse::ok("Plan retrieved", plan))
}

async fn flow(State(state): State<AppState>, workspace: Workspace) -> AppResult<Vec<FlowWindow>> {
    let entries = entries::services::list_upcoming(&state.db, &workspace.id).await?;
    let windows = services::flow(today(), &entries);
    Ok(ApiResponse::ok("Flow retrieved", windows))
}
