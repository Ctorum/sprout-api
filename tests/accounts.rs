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
    let base = "/scopes/personal/accounts";

    let (status, body) = send(
        &app,
        Method::POST,
        base,
        token,
        Some(json!({"name": "Card", "kind": "card", "balance": -700})),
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
        Some(json!({"kind": "savings", "balance": 50})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut expected = created.clone();
    expected["kind"] = json!("savings");
    expected["balance"] = json!(50);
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
    let base = "/scopes/personal/accounts";

    for bad in [
        json!({"name": " ", "kind": "cash", "balance": 0}),
        json!({"name": "a", "kind": "crypto", "balance": 0}),
        json!({"name": "a", "kind": "cash", "balance": 1.5}),
        json!({"name": "a", "kind": "cash"}),
    ] {
        let (status, body) = send(&app, Method::POST, base, token, Some(bad.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad} {body}");
    }

    let (_, body) = send(
        &app,
        Method::POST,
        base,
        token,
        Some(json!({"name": "Card", "kind": "card", "balance": -700})),
    )
    .await;
    let created = body["data"].clone();
    let uri = format!("{base}/{}", created["id"].as_str().unwrap());
    for bad in [
        json!({"name": ""}),
        json!({"kind": "crypto"}),
        json!({"balance": "1"}),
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
    let base = "/scopes/personal/accounts";
    let (_, body) = send(
        &app,
        Method::POST,
        base,
        Some(&owner.token),
        Some(json!({"name": "Card", "kind": "card", "balance": -700})),
    )
    .await;
    let id = body["data"]["id"].as_str().unwrap().to_string();

    let (_, body) = send(&app, Method::GET, base, Some(&intruder.token), None).await;
    assert_eq!(body["data"], json!([]));

    for (token, scope) in [(&intruder.token, "personal"), (&owner.token, "company")] {
        let uri = format!("/scopes/{scope}/accounts/{id}");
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
        json!({"name": "Card", "kind": "card", "balance": -700})["name"]
    );

    let (status, _) = send(&app, Method::GET, base, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
