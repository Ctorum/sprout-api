mod common;

use axum::http::{Method, StatusCode};
use common::{register, send, test_app};
use serde_json::json;
use sprout_api::infra::models::today;
use sqlx::PgPool;

const CASHFLOW: &str = "/scopes/personal/cashflow";
const NETWORTH: &str = "/scopes/personal/networth";
const SNAPSHOTS: &str = "/scopes/personal/networth/snapshots";

#[sqlx::test]
async fn cashflow_patch_changes_only_sent_fields(db: PgPool) {
    let app = test_app(db);
    let ana = register(&app, "a@x.io").await;
    let token = Some(&*ana.token);

    let input = json!({"income": 100, "expenses": 40});
    let (status, _) = send(&app, Method::PATCH, CASHFLOW, token, Some(input)).await;
    assert_eq!(status, StatusCode::OK);
    let input = json!({"expenses": 0});
    let (_, body) = send(&app, Method::PATCH, CASHFLOW, token, Some(input)).await;
    assert_eq!(body["data"], json!({"income": 100, "expenses": 0}));

    for bad in [json!({"income": -1}), json!({"expenses": 1.5})] {
        let (status, _) = send(&app, Method::PATCH, CASHFLOW, token, Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    let (_, body) = send(&app, Method::GET, "/scopes/company", token, None).await;
    assert_eq!(body["data"]["income"], json!(0));
}

#[sqlx::test]
async fn snapshots_upsert_per_date_and_stay_in_their_workspace(db: PgPool) {
    let app = test_app(db);
    let ana = register(&app, "a@x.io").await;
    let bia = register(&app, "b@x.io").await;
    let token = Some(&*ana.token);

    let day = today();
    for input in [
        json!({"value": 5, "date": day}),
        json!({"value": 1, "date": "2025-01-31"}),
        json!({"value": -7, "date": day}),
    ] {
        let (status, _) = send(&app, Method::POST, SNAPSHOTS, token, Some(input)).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    for bad in [
        json!({}),
        json!({"value": 1, "date": today() + chrono::Days::new(3)}),
        json!({"value": 1, "date": "2025-02-30"}),
        json!({"value": 1, "date": "+200000-01-01"}),
    ] {
        let (status, _) = send(&app, Method::POST, SNAPSHOTS, token, Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    let (_, body) = send(&app, Method::GET, NETWORTH, token, None).await;
    assert_eq!(
        body["data"],
        json!([{"date": "2025-01-31", "value": 1}, {"date": day, "value": -7}])
    );
    let (_, body) = send(&app, Method::GET, NETWORTH, Some(&bia.token), None).await;
    assert_eq!(body["data"], json!([]));

    let before = today();
    let input = json!({"value": 3});
    let (_, body) = send(&app, Method::POST, SNAPSHOTS, token, Some(input)).await;
    let dated = &body["data"]["date"];
    assert!(
        *dated == json!(before) || *dated == json!(today()),
        "{body}"
    );
}
