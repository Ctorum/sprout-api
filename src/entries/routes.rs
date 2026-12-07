use crate::AppState;
use crate::auth::extractors::Workspace;
use crate::entries::models::Entry;
use crate::entries::schemas::{EntryPatch, NewEntry};
use crate::entries::services;
use crate::infra::schemas::{ApiResponse, AppResult, ValidJson};
use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, patch};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scopes/{scope}/entries", get(list).post(create))
        .route("/scopes/{scope}/entries/{id}", patch(update).delete(remove))
}

async fn list(State(state): State<AppState>, workspace: Workspace) -> AppResult<Vec<Entry>> {
    let entries = services::list(&state.db, &workspace.id).await?;
    Ok(ApiResponse::ok("Entries retrieved", entries))
}

async fn create(
    State(state): State<AppState>,
    workspace: Workspace,
    ValidJson(input): ValidJson<NewEntry>,
) -> AppResult<Entry> {
    let entry = services::create(&state.db, &workspace.id, input).await?;
    Ok(ApiResponse::created("Entry created", entry))
}

async fn update(
    State(state): State<AppState>,
    workspace: Workspace,
    Path((_, id)): Path<(String, String)>,
    ValidJson(input): ValidJson<EntryPatch>,
) -> AppResult<Entry> {
    let entry = services::update(&state.db, &workspace.id, &id, input).await?;
    Ok(ApiResponse::ok("Entry updated", entry))
}

async fn remove(
    State(state): State<AppState>,
    workspace: Workspace,
    Path((_, id)): Path<(String, String)>,
) -> AppResult<()> {
    services::delete(&state.db, &workspace.id, &id).await?;
    Ok(ApiResponse::message("Entry deleted"))
}
