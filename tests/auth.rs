mod common;

use axum::http::{Method, StatusCode};
use common::{register, send, test_app, workspace_id};
use serde_json::json;
use sprout_api::auth::services::issue_token;
use sprout_api::seed::seed_demo;
use sqlx::PgPool;

#[sqlx::test]
async fn register_login_and_me(db: PgPool) {
    let app = test_app(db);
    let input = json!({"name": " Ana ", "email": "Ana@X.io", "password": "password123"});

    let (status, body) = send(
        &app,
        Method::POST,
        "/auth/register",
        None,
        Some(input.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["data"]["user"]["email"], json!("ana@x.io"));
    assert_eq!(body["data"]["user"]["name"], json!("Ana"));

    let (status, _) = send(&app, Method::POST, "/auth/register", None, Some(input)).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let login = json!({"email": "ana@x.io", "password": "password123"});
    let (status, body) = send(&app, Method::POST, "/auth/login", None, Some(login)).await;
    assert_eq!(status, StatusCode::OK);
    let token = body["data"]["token"].as_str().unwrap();

    let (status, body) = send(&app, Method::GET, "/auth/me", Some(token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["email"], json!("ana@x.io"));

    for (email, password) in [("ana@x.io", "wrong-password"), ("no@x.io", "password123")] {
        let login = json!({"email": email, "password": password});
        let (status, _) = send(&app, Method::POST, "/auth/login", None, Some(login)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
}

#[sqlx::test]
async fn bad_input_is_a_400_envelope(db: PgPool) {
    let app = test_app(db);
    for input in [
        json!({"name": "A", "email": "a@x.io", "password": "short"}),
        json!({"name": "  ", "email": "a@x.io", "password": "password123"}),
        json!({"name": "A", "email": "nope", "password": "password123"}),
        json!({"email": "a@x.io"}),
    ] {
        let (status, body) = send(&app, Method::POST, "/auth/register", None, Some(input)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["success"], json!(false));
        assert!(body["detail"].is_string());
    }
}

#[sqlx::test]
async fn protected_routes_reject_missing_forged_and_orphan_tokens(db: PgPool) {
    let app = test_app(db);
    let user = register(&app, "a@x.io").await;
    let forged = issue_token("another-secret-another-secret-xx", &user.id).unwrap();
    let orphan = issue_token(common::JWT_SECRET, "usr_gone").unwrap();

    for uri in ["/auth/me", "/scopes", "/scopes/personal", "/scopes/nope"] {
        for token in [None, Some("garbage"), Some(&*forged), Some(&*orphan)] {
            let (status, _) = send(&app, Method::GET, uri, token, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} {token:?}");
        }
    }
}

#[sqlx::test]
async fn scopes_are_listed_and_unknown_ones_are_404(db: PgPool) {
    let app = test_app(db);
    let user = register(&app, "a@x.io").await;
    let token = Some(&*user.token);

    let (status, body) = send(&app, Method::GET, "/scopes", token, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["data"],
        json!([{"id": "personal"}, {"id": "household"}, {"id": "company"}])
    );

    let (status, body) = send(&app, Method::GET, "/scopes/personal", token, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["data"],
        json!({
            "netWorth": 0, "netWorthHistory": [], "income": 0, "expenses": 0,
            "goals": [], "upcoming": [], "holdings": [], "accounts": []
        })
    );

    let (_, body) = send(&app, Method::GET, "/scopes/household", token, None).await;
    assert_eq!(body["data"]["members"][0]["name"], json!("Test"));

    let (status, _) = send(&app, Method::GET, "/scopes/couple", token, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn users_only_see_their_own_workspaces(db: PgPool) {
    let app = test_app(db.clone());
    let ana = register(&app, "a@x.io").await;
    let bia = register(&app, "b@x.io").await;
    sqlx::query(
        "INSERT INTO accounts (id, workspace_id, name, kind, balance) VALUES ('acct_a', $1, 'Mine', 'cash', 1)",
    )
    .bind(workspace_id(&db, &ana, "personal").await)
    .execute(&db)
    .await
    .unwrap();

    let (_, body) = send(
        &app,
        Method::GET,
        "/scopes/personal",
        Some(&ana.token),
        None,
    )
    .await;
    assert_eq!(body["data"]["accounts"][0]["name"], json!("Mine"));
    let (_, body) = send(
        &app,
        Method::GET,
        "/scopes/personal",
        Some(&bia.token),
        None,
    )
    .await;
    assert_eq!(body["data"]["accounts"], json!([]));
}

#[sqlx::test]
async fn demo_seed_is_idempotent_and_ends_on_the_previous_month(db: PgPool) {
    seed_demo(&db).await.unwrap();
    seed_demo(&db).await.unwrap();
    let app = test_app(db);

    let login = json!({"email": "demo@sprout.local", "password": "sprout-demo"});
    let (status, body) = send(&app, Method::POST, "/auth/login", None, Some(login)).await;
    assert_eq!(status, StatusCode::OK);
    let token = body["data"]["token"].as_str().unwrap();

    let (_, body) = send(&app, Method::GET, "/scopes/personal", Some(token), None).await;
    let data = &body["data"];
    assert_eq!(data["netWorth"], json!(84320));
    assert_eq!(data["goals"].as_array().unwrap().len(), 3);
    assert_eq!(data["goals"][0]["history"].as_array().unwrap().len(), 12);
    assert_eq!(data["goals"][0]["history"][11], json!(17200));
    assert_eq!(data["upcoming"].as_array().unwrap().len(), 5);
    assert_eq!(data["upcoming"][0]["inDays"], json!(3));
    assert_eq!(data["holdings"].as_array().unwrap().len(), 3);
}

#[sqlx::test]
async fn nul_in_an_email_is_a_400(db: PgPool) {
    let app = test_app(db);
    let input = json!({"name": "A", "email": "a\0@x.io", "password": "password123"});
    for uri in ["/auth/register", "/auth/login"] {
        let (status, _) = send(&app, Method::POST, uri, None, Some(input.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
    }
}
