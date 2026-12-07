use crate::AppState;
use crate::accounts::models::Account;
use crate::accounts::schemas::{AccountPatch, NewAccount};
use crate::accounts::services;
use crate::auth::extractors::Workspace;
use crate::infra::schemas::{ApiResponse, AppResult, ValidJson};
use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, patch};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scopes/{scope}/accounts", get(list).post(create))
        .route(
            "/scopes/{scope}/accounts/{id}",
            patch(update).delete(remove),
        )
}

async fn list(State(state): State<AppState>, workspace: Workspace) -> AppResult<Vec<Account>> {
    let accounts = services::list(&state.db, &workspace.id).await?;
    Ok(ApiResponse::ok("Accounts retrieved", accounts))
}

async fn create(
    State(state): State<AppState>,
    workspace: Workspace,
    ValidJson(input): ValidJson<NewAccount>,
) -> AppResult<Account> {
    let account = services::create(&state.db, &workspace.id, input).await?;
    Ok(ApiResponse::created("Account created", account))
}

async fn update(
    State(state): State<AppState>,
    workspace: Workspace,
    Path((_, id)): Path<(String, String)>,
    ValidJson(input): ValidJson<AccountPatch>,
) -> AppResult<Account> {
    let account = services::update(&state.db, &workspace.id, &id, input).await?;
    Ok(ApiResponse::ok("Account updated", account))
}

async fn remove(
    State(state): State<AppState>,
    workspace: Workspace,
    Path((_, id)): Path<(String, String)>,
) -> AppResult<()> {
    services::delete(&state.db, &workspace.id, &id).await?;
    Ok(ApiResponse::message("Account deleted"))
}
