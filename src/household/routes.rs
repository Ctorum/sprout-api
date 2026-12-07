use crate::AppState;
use crate::auth::extractors::Workspace;
use crate::household::models::{Invite, MemberView};
use crate::household::schemas::{JoinInput, MemberInput, MemberPatch};
use crate::household::services;
use crate::infra::schemas::{ApiResponse, AppResult, ValidJson};
use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, patch, post};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scopes/{scope}/members", get(list).post(create))
        .route("/scopes/{scope}/members/{id}", patch(update).delete(remove))
        .route("/scopes/{scope}/invite", get(invite))
        .route("/scopes/{scope}/join", post(join))
        .route("/scopes/{scope}/leave", post(leave))
}

async fn list(State(state): State<AppState>, workspace: Workspace) -> AppResult<Vec<MemberView>> {
    workspace.require_household()?;
    let members = services::member_views(&state.db, &workspace.id, &workspace.user.id).await?;
    Ok(ApiResponse::ok("Members retrieved", members))
}

async fn create(
    State(state): State<AppState>,
    workspace: Workspace,
    ValidJson(input): ValidJson<MemberInput>,
) -> AppResult<MemberView> {
    workspace.require_household()?;
    let member =
        services::create_member(&state.db, &workspace.id, &workspace.user.id, input).await?;
    Ok(ApiResponse::created("Member created", member))
}

async fn update(
    State(state): State<AppState>,
    workspace: Workspace,
    Path((_, id)): Path<(String, String)>,
    ValidJson(input): ValidJson<MemberPatch>,
) -> AppResult<MemberView> {
    workspace.require_household()?;
    let member =
        services::update_member(&state.db, &workspace.id, &workspace.user.id, &id, input).await?;
    Ok(ApiResponse::ok("Member updated", member))
}

async fn remove(
    State(state): State<AppState>,
    workspace: Workspace,
    Path((_, id)): Path<(String, String)>,
) -> AppResult<()> {
    workspace.require_household()?;
    services::delete_member(&state.db, &workspace.id, &workspace.user.id, &id).await?;
    Ok(ApiResponse::message("Member deleted"))
}

async fn invite(State(state): State<AppState>, workspace: Workspace) -> AppResult<Invite> {
    workspace.require_household()?;
    let invite = services::invite(&state.db, &workspace.id, &workspace.user.id).await?;
    Ok(ApiResponse::ok("Invite code retrieved", invite))
}

async fn join(
    State(state): State<AppState>,
    workspace: Workspace,
    ValidJson(input): ValidJson<JoinInput>,
) -> AppResult<()> {
    workspace.require_household()?;
    services::join(&state.db, &workspace.user, &input.code).await?;
    Ok(ApiResponse::message("Joined household"))
}

async fn leave(State(state): State<AppState>, workspace: Workspace) -> AppResult<()> {
    workspace.require_household()?;
    services::leave(&state.db, &workspace.user.id).await?;
    Ok(ApiResponse::message("Left household"))
}
