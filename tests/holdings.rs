mod common;

use axum::http::{Method, StatusCode};
use common::{register, send, test_app};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn creates_patches_and_deletes(db: PgPool) {
    let app = test_app(db);
    let user = register(&app, "a@x.io").await;
    let token = Some(user.token.as_str());
    let base = "/scopes/personal/holdings";

    let (status, body) = send(
        &app,
        Method::POST,
        base,
        token,
        Some(json!({"name": "CDB", "value": 100, "change": -1.5})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let created = body["data"].clone();
    let uri = format!("{base}/{}", created["id"].as_str().unwrap());

    let (status, body) = send(&app, Method::PATCH, &uri, token, Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], created);

    let (status, body) = send(
        &app,
        Method::PATCH,
        &uri,
        token,
        Some(json!({"value": 0, "change": 2.25})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut expected = created.clone();
    expected["value"] = json!(0);
    expected["change"] = json!(2.25);
    assert_eq!(body["data"], expected);
    let (_, body) = send(&app, Method::GET, base, token, None).await;
    assert_eq!(body["data"], json!([expected]));

    let (status, body) = send(&app, Method::DELETE, &uri, token, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["success"], json!(true));
    let (status, _) = send(&app, Method::DELETE, &uri, token, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&app, Method::PATCH, &uri, token, Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn rejects_invalid_input(db: PgPool) {
    let app = test_app(db);
    let user = register(&app, "a@x.io").await;
    let token = Some(user.token.as_str());
    let base = "/scopes/personal/holdings";

    for bad in [
        json!({"name": " ", "value": 1, "change": 0}),
        json!({"name": "a", "value": -1, "change": 0}),
        json!({"name": "a", "value": 1.5, "change": 0}),
        json!({"name": "a", "value": 1}),
    ] {
        let (status, body) = send(&app, Method::POST, base, token, Some(bad.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad} {body}");
    }

    let (_, body) = send(
        &app,
        Method::POST,
        base,
        token,
        Some(json!({"name": "CDB", "value": 100, "change": -1.5})),
    )
    .await;
    let created = body["data"].clone();
    let uri = format!("{base}/{}", created["id"].as_str().unwrap());
    for bad in [
        json!({"name": ""}),
        json!({"value": -1}),
        json!({"change": "up"}),
    ] {
        let (status, body) = send(&app, Method::PATCH, &uri, token, Some(bad.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad} {body}");
    }
    let (_, body) = send(&app, Method::GET, base, token, None).await;
    assert_eq!(body["data"], json!([created]));
}

#[sqlx::test]
async fn other_users_and_scopes_cannot_reach_an_item(db: PgPool) {
    let app = test_app(db);
    let owner = register(&app, "owner@x.io").await;
    let intruder = register(&app, "intruder@x.io").await;
    let base = "/scopes/personal/holdings";
    let (_, body) = send(
        &app,
        Method::POST,
        base,
        Some(&owner.token),
        Some(json!({"name": "CDB", "value": 100, "change": -1.5})),
    )
    .await;
    let id = body["data"]["id"].as_str().unwrap().to_string();

    let (_, body) = send(&app, Method::GET, base, Some(&intruder.token), None).await;
    assert_eq!(body["data"], json!([]));

    for (token, scope) in [(&intruder.token, "personal"), (&owner.token, "company")] {
        let uri = format!("/scopes/{scope}/holdings/{id}");
        let (status, _) = send(
            &app,
            Method::PATCH,
            &uri,
            Some(token),
            Some(json!({"name": "Stolen"})),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = send(&app, Method::DELETE, &uri, Some(token), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    let (_, body) = send(&app, Method::GET, base, Some(&owner.token), None).await;
    assert_eq!(
        body["data"][0]["name"],
        json!({"name": "CDB", "value": 100, "change": -1.5})["name"]
    );

    let (status, _) = send(&app, Method::GET, base, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn oversized_input_is_rejected(db: sqlx::PgPool) {
    let app = common::test_app(db);
    let user = common::register(&app, "limits@example.com").await;
    for body in [
        serde_json::json!({"name": "x".repeat(121), "value": 1, "change": 0}),
        serde_json::json!({"name": "ok", "value": 1_000_000_000_000_i64, "change": 0}),
        serde_json::json!({"name": "ok", "value": 1, "change": 1e308}),
    ] {
        let (status, _) = common::send(
            &app,
            axum::http::Method::POST,
            "/scopes/personal/holdings",
            Some(&user.token),
            Some(body),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    }
}
