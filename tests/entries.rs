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
    let base = "/scopes/personal/entries";

    let (status, body) = send(
        &app,
        Method::POST,
        base,
        token,
        Some(json!({"name": "Rent", "amount": 100, "kind": "debt", "dueDate": "2030-01-02"})),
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
        Some(json!({"amount": 250, "settled": true})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut expected = created.clone();
    expected["amount"] = json!(250);
    expected["settled"] = json!(true);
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
    let base = "/scopes/personal/entries";

    for bad in [
        json!({"name": " ", "amount": 1, "kind": "debt", "dueDate": "2030-01-02"}),
        json!({"name": "a", "amount": 0, "kind": "debt", "dueDate": "2030-01-02"}),
        json!({"name": "a", "amount": 1, "kind": "gift", "dueDate": "2030-01-02"}),
        json!({"name": "a", "amount": 1, "kind": "debt", "dueDate": "2030-02-30"}),
        json!({"name": "a", "amount": 1, "kind": "debt", "dueDate": "-200000-01-01"}),
        json!({"name": "a", "amount": 1, "kind": "debt"}),
    ] {
        let (status, body) = send(&app, Method::POST, base, token, Some(bad.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad} {body}");
    }

    let (_, body) = send(
        &app,
        Method::POST,
        base,
        token,
        Some(json!({"name": "Rent", "amount": 100, "kind": "debt", "dueDate": "2030-01-02"})),
    )
    .await;
    let created = body["data"].clone();
    let uri = format!("{base}/{}", created["id"].as_str().unwrap());
    for bad in [
        json!({"name": ""}),
        json!({"amount": -1}),
        json!({"dueDate": "3000-01-01"}),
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
    let base = "/scopes/personal/entries";
    let (_, body) = send(
        &app,
        Method::POST,
        base,
        Some(&owner.token),
        Some(json!({"name": "Rent", "amount": 100, "kind": "debt", "dueDate": "2030-01-02"})),
    )
    .await;
    let id = body["data"]["id"].as_str().unwrap().to_string();

    let (_, body) = send(&app, Method::GET, base, Some(&intruder.token), None).await;
    assert_eq!(body["data"], json!([]));

    for (token, scope) in [(&intruder.token, "personal"), (&owner.token, "company")] {
        let uri = format!("/scopes/{scope}/entries/{id}");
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
        json!({"name": "Rent", "amount": 100, "kind": "debt", "dueDate": "2030-01-02"})["name"]
    );

    let (status, _) = send(&app, Method::GET, base, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn lists_by_due_date_with_defaults(db: PgPool) {
    let app = test_app(db);
    let user = register(&app, "a@x.io").await;
    let token = Some(user.token.as_str());
    let base = "/scopes/personal/entries";
    for date in ["2031-01-01", "2030-01-01"] {
        let body = json!({"name": "a", "amount": 1, "kind": "credit", "dueDate": date});
        send(&app, Method::POST, base, token, Some(body)).await;
    }

    let (_, body) = send(&app, Method::GET, base, token, None).await;
    assert_eq!(body["data"][0]["dueDate"], json!("2030-01-01"));
    assert_eq!(body["data"][0]["confirmed"], json!(false));
    assert_eq!(body["data"][0]["settled"], json!(false));
    assert!(body["data"][0]["inDays"].as_i64().unwrap() > 0);
}
