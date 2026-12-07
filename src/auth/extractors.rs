use crate::AppState;
use crate::auth::models::User;
use crate::auth::services::token_subject;
use crate::infra::schemas::AppError;
use crate::scopes::enums::Scope;
use axum::extract::{ConnectInfo, FromRequestParts, RawPathParams};
use axum::http::header;
use axum::http::request::Parts;
use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

pub struct AuthUser(pub User);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let rejected = || AppError::Unauthorized("missing or invalid token".to_string());
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token)
            .ok_or_else(rejected)?;
        let user_id = token_subject(&state.settings.jwt_secret, token).ok_or_else(rejected)?;
        sqlx::query_as("SELECT id, email, name FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await?
            .map(AuthUser)
            .ok_or_else(rejected)
    }
}

pub struct ClientIp(pub IpAddr);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let forwarded = (state.settings.trusted_proxy_hops as usize)
            .checked_sub(1)
            .and_then(|skip| {
                parts
                    .headers
                    .get_all("x-forwarded-for")
                    .iter()
                    .rev()
                    .flat_map(|value| value.to_str().unwrap_or_default().rsplit(','))
                    .nth(skip)?
                    .trim()
                    .parse()
                    .ok()
            });
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(address)| address.ip());
        Ok(Self(
            forwarded
                .or(peer)
                .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
        ))
    }
}

pub struct Workspace {
    pub id: String,
    pub scope: Scope,
    pub user: User,
}

impl Workspace {
    pub fn require_household(&self) -> Result<(), AppError> {
        match self.scope {
            Scope::Household => Ok(()),
            _ => Err(AppError::NotFound),
        }
    }

    pub fn require_company(&self) -> Result<(), AppError> {
        match self.scope {
            Scope::Company => Ok(()),
            _ => Err(AppError::NotFound),
        }
    }
}

impl FromRequestParts<AppState> for Workspace {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let AuthUser(user) = AuthUser::from_request_parts(parts, state).await?;
        let params = RawPathParams::from_request_parts(parts, state)
            .await
            .map_err(|_| AppError::NotFound)?;
        let scope = params
            .iter()
            .find(|(key, _)| *key == "scope")
            .and_then(|(_, value)| Scope::parse(value))
            .ok_or(AppError::NotFound)?;
        let id = sqlx::query_scalar(
            "SELECT workspace_id FROM memberships WHERE user_id = $1 AND scope = $2",
        )
        .bind(&user.id)
        .bind(scope.as_str())
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound)?;
        Ok(Self { id, scope, user })
    }
}
