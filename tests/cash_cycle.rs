mod common;

use axum::http::{Method, StatusCode};
use common::{register, send, test_app};
use serde_json::json;
use sprout_api::seed::seed_demo;
use sqlx::PgPool;

const CYCLE: &str = "/scopes/company/cash-cycle";

#[sqlx::test]
async fn cash_cycle_is_set_together_then_patched(db: PgPool) {
    let app = test_app(db);
    let ana = register(&app, "a@x.io").await;
    let bia = register(&app, "b@x.io").await;
    let token = Some(&*ana.token);

    let (_, body) = send(&app, Method::GET, "/scopes/company", token, None).await;
    assert!(body["data"].get("cashCycle").is_none(), "{body}");

    for bad in [
        json!({}),
        json!({"receivableDays": 45}),
        json!({"payableDays": 15}),
        json!({"receivableDays": -1, "payableDays": 15}),
        json!({"receivableDays": 45, "payableDays": 366}),
        json!({"receivableDays": 1.5, "payableDays": 15}),
    ] {
        let (status, body) = send(&app, Method::PATCH, CYCLE, token, Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }

    let cashflow = json!({"expenses": 1000});
    let uri = "/scopes/company/cashflow";
    send(&app, Method::PATCH, uri, token, Some(cashflow)).await;
    let input = json!({"receivableDays": 365, "payableDays": 364});
    let (status, body) = send(&app, Method::PATCH, CYCLE, token, Some(input)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"],
        json!({"receivableDays": 365, "payableDays": 364, "gapDays": 1, "cashNeeded": 34})
    );

    let input = json!({"receivableDays": 0});
    let (_, body) = send(&app, Method::PATCH, CYCLE, token, Some(input)).await;
    let expected =
        json!({"receivableDays": 0, "payableDays": 364, "gapDays": -364, "cashNeeded": 0});
    assert_eq!(body["data"], expected);
    let (_, body) = send(&app, Method::GET, "/scopes/company", token, None).await;
    assert_eq!(body["data"]["cashCycle"], expected);

    let (_, body) = send(&app, Method::GET, "/scopes/company", Some(&bia.token), None).await;
    assert!(body["data"].get("cashCycle").is_none(), "{body}");

    for scope in ["personal", "household"] {
        let input = json!({"receivableDays": 1, "payableDays": 1});
        let uri = format!("/scopes/{scope}/cash-cycle");
        let (status, _) = send(&app, Method::PATCH, &uri, token, Some(input)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let input = json!({"receivableDays": 999});
        let (status, _) = send(&app, Method::PATCH, &uri, token, Some(input)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}

#[sqlx::test]
async fn demo_company_has_a_cash_cycle(db: PgPool) {
    seed_demo(&db).await.unwrap();
    let app = test_app(db);
    let login = json!({"email": "demo@sprout.local", "password": "sprout-demo"});
    let (_, body) = send(&app, Method::POST, "/auth/login", None, Some(login)).await;
    let token = body["data"]["token"].as_str().unwrap().to_string();

    let (_, body) = send(&app, Method::GET, "/scopes/company", Some(&token), None).await;
    assert_eq!(
        body["data"]["cashCycle"],
        json!({"receivableDays": 45, "payableDays": 15, "gapDays": 30, "cashNeeded": 21300})
    );
}
