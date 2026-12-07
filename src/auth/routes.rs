use crate::AppState;
use crate::auth::extractors::AuthUser;
use crate::auth::models::User;
use crate::auth::schemas::{LoginInput, RegisterInput, Session};
use crate::auth::services;
use crate::infra::schemas::{ApiResponse, AppResult, ValidJson};
use axum::Router;
use axum::extract::State;
use axum::routing::{get, post};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/me", get(me))
}

async fn register(
    State(state): State<AppState>,
    ValidJson(input): ValidJson<RegisterInput>,
) -> AppResult<Session> {
    let hash = services::hash_password(input.password).await?;
    let mut tx = state.db.begin().await?;
    let user = services::create_user(&mut tx, &input.name, &input.email, &hash).await?;
    tx.commit().await?;
    let token = services::issue_token(&state.settings.jwt_secret, &user.id)?;
    Ok(ApiResponse::created(
        "Account created",
        Session { token, user },
    ))
}

async fn login(
    State(state): State<AppState>,
    ValidJson(input): ValidJson<LoginInput>,
) -> AppResult<Session> {
    let user = services::authenticate(&state.db, &input.email, input.password).await?;
    let token = services::issue_token(&state.settings.jwt_secret, &user.id)?;
    Ok(ApiResponse::ok("Logged in", Session { token, user }))
}

async fn me(AuthUser(user): AuthUser) -> AppResult<User> {
    Ok(ApiResponse::ok("Authenticated user", user))
}
