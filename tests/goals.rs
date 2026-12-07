mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::{register, send, test_app, workspace_id};
use serde_json::{Value, json};
use sprout_api::infra::models::{current_month_index, month_from_index};
use sqlx::PgPool;

fn month(offset: i32) -> String {
    month_from_index(current_month_index() + offset)
}

async fn create(app: &Router, token: &str, scope: &str, body: Value) -> (StatusCode, Value) {
    let uri = format!("/scopes/{scope}/goals");
    send(app, Method::POST, &uri, Some(token), Some(body)).await
}

#[sqlx::test]
async fn crud_contributions_and_start_guard(db: PgPool) {
    let app = test_app(db);
    let user = register(&app, "a@x.io").await;
    let token = Some(user.token.as_str());

    let body = json!({"name": " Trip ", "target": 100, "months": 10, "start": month(-2)});
    let (status, body) = create(&app, &user.token, "personal", body).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["name"], json!("Trip"));
    assert_eq!(body["data"]["history"], json!([0, 0]));
    let uri = format!(
        "/scopes/personal/goals/{}",
        body["data"]["id"].as_str().unwrap()
    );
    let contributions = format!("{uri}/contributions");

    for (input, expected) in [
        (json!({"amount": 10, "month": month(-1)}), 201),
        (json!({"amount": 5}), 201),
        (json!({"amount": 5, "month": month(0)}), 409),
        (json!({"amount": 5, "month": month(1)}), 400),
        (json!({"amount": 5, "month": month(-3)}), 400),
        (json!({"amount": 0, "month": month(-2)}), 400),
        (json!({"amount": 5, "month": "2026-13"}), 400),
    ] {
        let (status, body) = send(&app, Method::POST, &contributions, token, Some(input)).await;
        assert_eq!(status.as_u16(), expected, "{body}");
    }

    let (status, _) = send(
        &app,
        Method::PATCH,
        &uri,
        token,
        Some(json!({"start": month(0), "name": "Moved"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, body) = send(&app, Method::GET, &uri, token, None).await;
    assert_eq!(body["data"]["name"], json!("Trip"));
    assert_eq!(body["data"]["start"], json!(month(-2)));
    assert_eq!(body["data"]["history"], json!([0, 10, 15]));

    let (status, body) = send(
        &app,
        Method::PATCH,
        &uri,
        token,
        Some(json!({"start": month(-1), "target": 15})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["history"], json!([10, 15]));
    assert_eq!(body["data"]["months"], json!(10));

    let (_, body) = send(&app, Method::GET, &format!("{uri}/progress"), token, None).await;
    assert_eq!(body["data"]["saved"], json!(15));
    assert_eq!(body["data"]["arrival"], json!(month(0)));

    for input in [
        json!({"name": " "}),
        json!({"target": 0}),
        json!({"months": 601}),
        json!({"start": "x"}),
        json!({"split": {}}),
    ] {
        let (status, body) = send(&app, Method::PATCH, &uri, token, Some(input)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }

    let (status, _) = send(&app, Method::DELETE, &uri, token, None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(&app, Method::GET, &uri, token, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn contributions_can_be_listed_corrected_and_deleted(db: PgPool) {
    let now = current_month_index();
    let month = |offset| month_from_index(now + offset);
    let app = test_app(db);
    let user = register(&app, "a@x.io").await;
    let token = Some(user.token.as_str());
    let body = json!({"name": "Trip", "target": 100, "months": 10, "start": month(-2)});
    let (_, body) = create(&app, &user.token, "personal", body).await;
    let uri = format!(
        "/scopes/personal/goals/{}/contributions",
        body["data"]["id"].as_str().unwrap()
    );
    for input in [
        json!({"amount": 5, "month": month(0)}),
        json!({"amount": 10, "month": month(-2)}),
    ] {
        send(&app, Method::POST, &uri, token, Some(input)).await;
    }

    let (status, body) = send(&app, Method::GET, &uri, token, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"],
        json!([{"month": month(-2), "amount": 10}, {"month": month(0), "amount": 5}])
    );

    let first = format!("{uri}/{}", month(-2));
    for input in [
        json!({"amount": 0}),
        json!({"amount": 1_000_000_000_000_i64}),
        json!({}),
    ] {
        let (status, body) = send(&app, Method::PUT, &first, token, Some(input)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    for missing in [month(-1), "nope".to_string(), "%00".to_string()] {
        let missing = format!("{uri}/{missing}");
        let (status, body) = send(
            &app,
            Method::PUT,
            &missing,
            token,
            Some(json!({"amount": 1})),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        let (status, body) = send(&app, Method::DELETE, &missing, token, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    }

    let (status, body) = send(&app, Method::PUT, &first, token, Some(json!({"amount": 7}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["history"], json!([7, 7, 12]));

    let (status, body) = send(&app, Method::DELETE, &first, token, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["history"], json!([0, 0, 5]));
    let (_, body) = send(&app, Method::GET, &uri, token, None).await;
    assert_eq!(body["data"], json!([{"month": month(0), "amount": 5}]));
}

#[sqlx::test]
async fn goals_stay_inside_their_workspace(db: PgPool) {
    let app = test_app(db);
    let owner = register(&app, "a@x.io").await;
    let other = register(&app, "b@x.io").await;
    let body = json!({"name": "Trip", "target": 100, "months": 10, "start": month(0)});
    let (_, body) = create(&app, &owner.token, "personal", body).await;
    let uri = format!(
        "/scopes/personal/goals/{}",
        body["data"]["id"].as_str().unwrap()
    );

    let contributions = format!("{uri}/contributions");
    let recorded = format!("{contributions}/{}", month(0));
    let (status, _) = send(
        &app,
        Method::POST,
        &contributions,
        Some(&owner.token),
        Some(json!({"amount": 9})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    for (method, uri, input) in [
        (Method::GET, contributions.clone(), None),
        (Method::PUT, recorded.clone(), Some(json!({"amount": 1}))),
        (Method::DELETE, recorded.clone(), None),
        (Method::GET, uri.clone(), None),
        (Method::GET, format!("{uri}/progress"), None),
        (Method::PATCH, uri.clone(), Some(json!({"name": "Mine"}))),
        (Method::DELETE, uri.clone(), None),
        (
            Method::POST,
            format!("{uri}/contributions"),
            Some(json!({"amount": 1})),
        ),
    ] {
        let (status, body) = send(&app, method, &uri, Some(&other.token), input).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri} {body}");
    }
    let (_, body) = send(
        &app,
        Method::GET,
        "/scopes/personal/goals",
        Some(&other.token),
        None,
    )
    .await;
    assert_eq!(body["data"], json!([]));
    let (_, body) = send(&app, Method::GET, &contributions, Some(&owner.token), None).await;
    assert_eq!(body["data"], json!([{"month": month(0), "amount": 9}]));
}

#[sqlx::test]
async fn split_rules(db: PgPool) {
    let app = test_app(db.clone());
    let user = register(&app, "a@x.io").await;
    let other = register(&app, "b@x.io").await;
    let member = |workspace: String| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, String>("SELECT id FROM members WHERE workspace_id = $1")
                .bind(workspace)
                .fetch_one(&db)
                .await
                .unwrap()
        }
    };
    let mine = member(workspace_id(&db, &user, "household").await).await;
    let theirs = member(workspace_id(&db, &other, "household").await).await;
    let goal = |split: Value| json!({"name": "Home", "target": 90, "months": 3, "start": month(0), "split": split});

    for (scope, split) in [
        ("personal", json!({ &mine: 100 })),
        ("household", json!({ &mine: 99 })),
        ("household", json!({ &mine: 101, "x": -1 })),
        ("household", json!({ &theirs: 100 })),
        ("household", json!({ &mine: 50, "nobody": 50 })),
    ] {
        let (status, body) = create(&app, &user.token, scope, goal(split)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    let (_, body) = send(
        &app,
        Method::GET,
        "/scopes/household/goals",
        Some(&user.token),
        None,
    )
    .await;
    assert_eq!(body["data"], json!([]));

    let (status, body) = create(&app, &user.token, "household", goal(json!({ &mine: 100 }))).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["split"], json!({ &mine: 100 }));
    let uri = format!(
        "/scopes/household/goals/{}",
        body["data"]["id"].as_str().unwrap()
    );

    let (_, body) = send(
        &app,
        Method::GET,
        "/scopes/household",
        Some(&user.token),
        None,
    )
    .await;
    assert_eq!(body["data"]["members"][0]["put"], json!(30));

    let (_, body) = send(
        &app,
        Method::PATCH,
        &uri,
        Some(&user.token),
        Some(json!({"name": "House"})),
    )
    .await;
    assert_eq!(body["data"]["split"], json!({ &mine: 100 }));
    let (status, body) = send(
        &app,
        Method::PATCH,
        &uri,
        Some(&user.token),
        Some(json!({"split": {}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["data"].get("split").is_none());
}
