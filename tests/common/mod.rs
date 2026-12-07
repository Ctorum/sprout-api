#![allow(dead_code)]

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use serde_json::Value;
use sprout_api::settings::Settings;
use sprout_api::{AppState, app};
use sqlx::PgPool;
use tower::ServiceExt;

pub const JWT_SECRET: &str = "test-secret-test-secret-test-secret";

pub fn test_app(db: PgPool) -> Router {
    test_app_behind(db, 0)
}

pub fn test_app_behind(db: PgPool, trusted_proxy_hops: u32) -> Router {
    let settings = Settings {
        database_url: String::new(),
        jwt_secret: JWT_SECRET.to_string(),
        port: 0,
        cors_origins: vec!["http://localhost:3000".parse().unwrap()],
        seed_demo: false,
        login_max_attempts: 5,
        login_window_seconds: 900,
        trusted_proxy_hops,
    };
    app(AppState::new(db, settings))
}

pub async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = match body {
        Some(json) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

pub struct TestUser {
    pub token: String,
    pub id: String,
}

pub async fn register(app: &Router, email: &str) -> TestUser {
    let body = serde_json::json!({"name": "Test", "email": email, "password": "password123"});
    let (status, body) = send(app, Method::POST, "/auth/register", None, Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    TestUser {
        token: body["data"]["token"].as_str().unwrap().to_string(),
        id: body["data"]["user"]["id"].as_str().unwrap().to_string(),
    }
}

pub async fn workspace_id(db: &PgPool, user: &TestUser, scope: &str) -> String {
    sqlx::query_scalar("SELECT workspace_id FROM memberships WHERE user_id = $1 AND scope = $2")
        .bind(&user.id)
        .bind(scope)
        .fetch_one(db)
        .await
        .unwrap()
}
