use crate::AppState;
use crate::auth::extractors::Workspace;
use crate::goals::models::Goal;
use crate::goals::progress::Progress;
use crate::goals::schemas::{ContributionInput, CreateGoalInput, UpdateGoalInput};
use crate::goals::services;
use crate::infra::schemas::{ApiResponse, AppError, AppResult, ValidJson};
use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use serde::Deserialize;

#[derive(Deserialize)]
struct GoalPath {
    id: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scopes/{scope}/goals", get(list).post(create))
        .route(
            "/scopes/{scope}/goals/{id}",
            get(show).patch(update).delete(remove),
        )
        .route("/scopes/{scope}/goals/{id}/progress", get(progress))
        .route("/scopes/{scope}/goals/{id}/contributions", post(contribute))
}

async fn list(State(state): State<AppState>, workspace: Workspace) -> AppResult<Vec<Goal>> {
    let goals = services::list(&state.db, &workspace.id).await?;
    Ok(ApiResponse::ok("Goals retrieved", goals))
}

async fn create(
    State(state): State<AppState>,
    workspace: Workspace,
    ValidJson(input): ValidJson<CreateGoalInput>,
) -> AppResult<Goal> {
    require_household_for_split(&workspace, input.split.is_some())?;
    let goal = services::create(&state.db, &workspace.id, input).await?;
    Ok(ApiResponse::created("Goal created", goal))
}

async fn show(
    State(state): State<AppState>,
    workspace: Workspace,
    Path(path): Path<GoalPath>,
) -> AppResult<Goal> {
    let goal = services::get(&state.db, &workspace.id, &path.id).await?;
    Ok(ApiResponse::ok("Goal retrieved", goal))
}

async fn update(
    State(state): State<AppState>,
    workspace: Workspace,
    Path(path): Path<GoalPath>,
    ValidJson(input): ValidJson<UpdateGoalInput>,
) -> AppResult<Goal> {
    require_household_for_split(&workspace, input.split.is_some())?;
    let goal = services::update(&state.db, &workspace.id, &path.id, input).await?;
    Ok(ApiResponse::ok("Goal updated", goal))
}

async fn remove(
    State(state): State<AppState>,
    workspace: Workspace,
    Path(path): Path<GoalPath>,
) -> Result<ApiResponse, AppError> {
    services::delete(&state.db, &workspace.id, &path.id).await?;
    Ok(ApiResponse::message("Goal deleted"))
}

async fn progress(
    State(state): State<AppState>,
    workspace: Workspace,
    Path(path): Path<GoalPath>,
) -> AppResult<Progress> {
    let goal = services::get(&state.db, &workspace.id, &path.id).await?;
    Ok(ApiResponse::ok("Progress retrieved", goal.progress))
}

async fn contribute(
    State(state): State<AppState>,
    workspace: Workspace,
    Path(path): Path<GoalPath>,
    ValidJson(input): ValidJson<ContributionInput>,
) -> AppResult<Goal> {
    let goal = services::contribute(&state.db, &workspace.id, &path.id, input).await?;
    Ok(ApiResponse::created("Contribution added", goal))
}

fn require_household_for_split(workspace: &Workspace, has_split: bool) -> Result<(), AppError> {
    if has_split && workspace.require_household().is_err() {
        return Err(AppError::BadRequest(
            "split is only allowed in the household scope".to_string(),
        ));
    }
    Ok(())
}
