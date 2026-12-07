use axum::Json;
use axum::extract::{FromRequest, Request};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;

#[derive(Serialize)]
pub struct ApiResponse<T = ()> {
    #[serde(skip)]
    status: StatusCode,
    success: bool,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl<T: Serialize> ApiResponse<T> {
    pub fn ok(message: &str, data: T) -> Self {
        Self::success(StatusCode::OK, message, Some(data))
    }

    pub fn created(message: &str, data: T) -> Self {
        Self::success(StatusCode::CREATED, message, Some(data))
    }

    fn success(status: StatusCode, message: &str, data: Option<T>) -> Self {
        Self {
            status,
            success: true,
            message: message.to_string(),
            data,
            detail: None,
        }
    }
}

impl ApiResponse {
    pub fn message(message: &str) -> Self {
        Self::success(StatusCode::OK, message, None)
    }
}

impl<T: Serialize> IntoResponse for ApiResponse<T> {
    fn into_response(self) -> Response {
        (self.status, Json(self)).into_response()
    }
}

#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound,
    Conflict(String),
    TooManyRequests(u64),
    Internal(String),
}

pub type AppResult<T> = Result<ApiResponse<T>, AppError>;

impl AppError {
    pub fn on_unique(message: &str) -> impl FnOnce(sqlx::Error) -> AppError + '_ {
        move |error| match error.as_database_error() {
            Some(db) if db.is_unique_violation() => AppError::Conflict(message.to_string()),
            _ => error.into(),
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        AppError::Internal(error.to_string())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let retry_after = match self {
            AppError::TooManyRequests(seconds) => Some(seconds),
            _ => None,
        };
        let (status, message, detail) = match self {
            AppError::BadRequest(detail) => {
                (StatusCode::BAD_REQUEST, "Invalid request", Some(detail))
            }
            AppError::Unauthorized(detail) => (
                StatusCode::UNAUTHORIZED,
                "Authentication required",
                Some(detail),
            ),
            AppError::Forbidden(detail) => (StatusCode::FORBIDDEN, "Forbidden", Some(detail)),
            AppError::NotFound => (StatusCode::NOT_FOUND, "Not found", None),
            AppError::Conflict(detail) => (StatusCode::CONFLICT, "Conflict", Some(detail)),
            AppError::TooManyRequests(_) => (
                StatusCode::TOO_MANY_REQUESTS,
                "Too many requests",
                Some("too many login attempts, try again later".to_string()),
            ),
            AppError::Internal(cause) => {
                tracing::error!("{cause}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Internal server error",
                    None,
                )
            }
        };
        let mut response = ApiResponse::<()> {
            status,
            success: false,
            message: message.to_string(),
            data: None,
            detail,
        }
        .into_response();
        if let Some(seconds) = retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, seconds.into());
        }
        response
    }
}

pub trait Validate {
    fn validate(&mut self) -> Result<(), AppError>;
}

pub struct ValidJson<T>(pub T);

pub const MAX_MONEY: i64 = 999_999_999_999;
const MAX_NAME_CHARS: usize = 120;

pub fn clean_name(name: &mut String) -> Result<(), AppError> {
    *name = name.trim().to_string();
    if name.is_empty() || name.contains('\0') || name.chars().count() > MAX_NAME_CHARS {
        return Err(AppError::BadRequest(format!(
            "name must have 1 to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(())
}

pub fn check_money(field: &str, value: i64, min: i64) -> Result<(), AppError> {
    if !(min..=MAX_MONEY).contains(&value) {
        return Err(AppError::BadRequest(format!(
            "{field} must be between {min} and {MAX_MONEY}"
        )));
    }
    Ok(())
}

impl<S, T> FromRequest<S> for ValidJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate,
{
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(mut input) = Json::<T>::from_request(request, state)
            .await
            .map_err(|rejection| AppError::BadRequest(rejection.body_text()))?;
        input.validate()?;
        Ok(Self(input))
    }
}
