use crate::AppState;
use crate::auth::extractors::Workspace;
use crate::holdings::models::Holding;
use crate::holdings::schemas::{HoldingPatch, NewHolding};
use crate::holdings::services;
use crate::infra::schemas::{ApiResponse, AppResult, ValidJson};
use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, patch};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scopes/{scope}/holdings", get(list).post(create))
        .route(
            "/scopes/{scope}/holdings/{id}",
            patch(update).delete(remove),
        )
}

async fn list(State(state): State<AppState>, workspace: Workspace) -> AppResult<Vec<Holding>> {
    let holdings = services::list(&state.db, &workspace.id).await?;
    Ok(ApiResponse::ok("Holdings retrieved", holdings))
}

async fn create(
    State(state): State<AppState>,
    workspace: Workspace,
    ValidJson(input): ValidJson<NewHolding>,
) -> AppResult<Holding> {
    let holding = services::create(&state.db, &workspace.id, input).await?;
    Ok(ApiResponse::created("Holding created", holding))
}

async fn update(
    State(state): State<AppState>,
    workspace: Workspace,
    Path((_, id)): Path<(String, String)>,
    ValidJson(input): ValidJson<HoldingPatch>,
) -> AppResult<Holding> {
    let holding = services::update(&state.db, &workspace.id, &id, input).await?;
    Ok(ApiResponse::ok("Holding updated", holding))
}

async fn remove(
    State(state): State<AppState>,
    workspace: Workspace,
    Path((_, id)): Path<(String, String)>,
) -> AppResult<()> {
    services::delete(&state.db, &workspace.id, &id).await?;
    Ok(ApiResponse::message("Holding deleted"))
}
