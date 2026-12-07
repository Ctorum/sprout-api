use crate::AppState;
use crate::auth::extractors::{AuthUser, Workspace};
use crate::infra::schemas::{ApiResponse, AppError, AppResult, ValidJson};
use crate::scopes::enums::Scope;
use crate::scopes::models::{CashCycle, Cashflow, NetWorthSnapshot};
use crate::scopes::schemas::{
    CashCyclePatch, CashflowPatch, ScopeData, ScopeSummary, SnapshotInput,
};
use crate::scopes::services;
use axum::Router;
use axum::extract::State;
use axum::routing::{get, patch, post};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scopes", get(list))
        .route("/scopes/{scope}", get(show))
        .route("/scopes/{scope}/cashflow", patch(update_cashflow))
        .route("/scopes/{scope}/cash-cycle", patch(update_cash_cycle))
        .route("/scopes/{scope}/networth", get(net_worth))
        .route("/scopes/{scope}/networth/snapshots", post(snapshot))
}

async fn list(_: AuthUser) -> AppResult<Vec<ScopeSummary>> {
    let scopes = Scope::ALL.map(|id| ScopeSummary { id }).into();
    Ok(ApiResponse::ok("Scopes retrieved", scopes))
}

async fn show(State(state): State<AppState>, workspace: Workspace) -> AppResult<ScopeData> {
    let data = services::scope_data(&state.db, &workspace.id, workspace.scope).await?;
    Ok(ApiResponse::ok("Scope retrieved", data))
}

async fn update_cashflow(
    State(state): State<AppState>,
    workspace: Workspace,
    ValidJson(input): ValidJson<CashflowPatch>,
) -> AppResult<Cashflow> {
    let cashflow = services::update_cashflow(&state.db, &workspace.id, input).await?;
    Ok(ApiResponse::ok("Cashflow updated", cashflow))
}

async fn update_cash_cycle(
    State(state): State<AppState>,
    workspace: Workspace,
    body: Result<ValidJson<CashCyclePatch>, AppError>,
) -> AppResult<CashCycle> {
    workspace.require_company()?;
    let ValidJson(input) = body?;
    let cycle = services::update_cash_cycle(&state.db, &workspace.id, input).await?;
    Ok(ApiResponse::ok("Cash cycle updated", cycle))
}

async fn net_worth(
    State(state): State<AppState>,
    workspace: Workspace,
) -> AppResult<Vec<NetWorthSnapshot>> {
    let history = services::net_worth_history(&state.db, &workspace.id).await?;
    Ok(ApiResponse::ok("Net worth retrieved", history))
}

async fn snapshot(
    State(state): State<AppState>,
    workspace: Workspace,
    ValidJson(input): ValidJson<SnapshotInput>,
) -> AppResult<NetWorthSnapshot> {
    let snapshot = services::save_snapshot(&state.db, &workspace.id, input).await?;
    Ok(ApiResponse::created("Snapshot saved", snapshot))
}
