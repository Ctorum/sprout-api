use crate::infra::schemas::AppError;
use crate::scopes::enums::Scope;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;

pub struct Workspace {
    pub id: String,
    pub scope: Scope,
}

impl<S: Send + Sync> FromRequestParts<S> for Workspace {
    type Rejection = AppError;

    async fn from_request_parts(_: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Err(AppError::Unauthorized(
            "authentication is not available yet".to_string(),
        ))
    }
}
