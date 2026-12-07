mod common;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode, header};
use axum::response::Response;
use common::{register, test_app, test_app_behind};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::net::SocketAddr;
use tokio::task::JoinSet;
use tower::ServiceExt;

const RIGHT: &str = "password123";
const WRONG: &str = "wrong-password";

async fn login(
    app: &Router,
    peer: &str,
    forwarded: Option<&str>,
    email: &str,
    password: &str,
) -> Response {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri("/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ORIGIN, "http://localhost:3000")
        .extension(ConnectInfo(
            format!("{peer}:5000").parse::<SocketAddr>().unwrap(),
        ));
    if let Some(forwarded) = forwarded {
        request = request.header("x-forwarded-for", forwarded);
    }
    let body = json!({"email": email, "password": password}).to_string();
    app.clone()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap()
}

async fn status(app: &Router, peer: &str, email: &str, password: &str) -> StatusCode {
    login(app, peer, None, email, password).await.status()
}

#[sqlx::test]
async fn blocks_the_guessing_address_and_not_the_account_owner(db: PgPool) {
    let app = test_app(db);
    register(&app, "a@x.io").await;

    for _ in 0..5 {
        let code = status(&app, "10.0.0.1", "a@x.io", WRONG).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
    }
    let response = login(&app, "10.0.0.1", None, " A@x.io", RIGHT).await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let headers = response.headers();
    let seconds: u64 = headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=900).contains(&seconds));
    assert_eq!(
        headers[header::ACCESS_CONTROL_EXPOSE_HEADERS],
        "retry-after"
    );
    let body: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(body["success"], json!(false));
    assert!(body["message"].is_string() && body["detail"].is_string());

    let code = status(&app, "10.0.0.2", "a@x.io", RIGHT).await;
    assert_eq!(code, StatusCode::OK);
}

#[sqlx::test]
async fn parallel_guesses_cannot_exceed_the_limit(db: PgPool) {
    let app = test_app(db);
    register(&app, "a@x.io").await;

    let mut guesses = JoinSet::new();
    for _ in 0..20 {
        let app = app.clone();
        guesses.spawn(async move { status(&app, "10.0.0.1", "a@x.io", WRONG).await });
    }
    let codes = guesses.join_all().await;
    let checked = codes.iter().filter(|&&c| c == StatusCode::UNAUTHORIZED);
    assert_eq!(checked.count(), 5);
}

#[sqlx::test]
async fn success_clears_the_count_and_an_address_has_a_total(db: PgPool) {
    let app = test_app(db);
    register(&app, "a@x.io").await;

    for _ in 0..3 {
        for _ in 0..4 {
            status(&app, "10.0.0.1", "a@x.io", WRONG).await;
        }
        let code = status(&app, "10.0.0.1", "a@x.io", RIGHT).await;
        assert_eq!(code, StatusCode::OK);
    }
    for number in 0..38 {
        let email = format!("{number}@x.io");
        let code = status(&app, "10.0.0.1", &email, WRONG).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED, "{email}");
    }
    let code = status(&app, "10.0.0.1", "a@x.io", RIGHT).await;
    assert_eq!(code, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn forwarded_header_is_ignored_unless_a_proxy_is_configured(db: PgPool) {
    for (hops, last) in [
        (0, StatusCode::TOO_MANY_REQUESTS),
        (1, StatusCode::UNAUTHORIZED),
    ] {
        let app = test_app_behind(db.clone(), hops);
        for number in 0..6 {
            let forwarded = format!("1.1.1.1, 10.1.0.{number}");
            let code = login(&app, "10.0.0.1", Some(&forwarded), "a@x.io", WRONG)
                .await
                .status();
            let expected = if number < 5 {
                StatusCode::UNAUTHORIZED
            } else {
                last
            };
            assert_eq!(code, expected, "hops {hops}, request {number}");
        }
    }
}
