mod common;

use axum::http::{Method, StatusCode};
use common::{send, test_app};
use serde_json::json;
use sprout_api::scopes::enums::Scope;
use sprout_api::scopes::services::scope_data;
use sqlx::PgPool;

#[sqlx::test]
async fn health_and_unknown_routes_use_the_envelope(db: PgPool) {
    let app = test_app(db);

    let (status, body) = send(&app, Method::GET, "/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"], json!({"status": "ok"}));

    let (status, body) = send(&app, Method::GET, "/nope", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["success"], json!(false));

    let (status, _) = send(&app, Method::GET, "/scopes/personal", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn scope_data_aggregates_one_workspace(db: PgPool) {
    sqlx::raw_sql(
        "INSERT INTO users (id, name, email, password_hash) VALUES ('u', 'A', 'a@x.io', 'h');
         INSERT INTO workspaces (id, scope, owner_id, income, expenses) VALUES
             ('w', 'household', 'u', 100, 40), ('other', 'personal', 'u', 1, 1);
         INSERT INTO members (id, workspace_id, name, income, expenses) VALUES ('m', 'w', 'A', 10, 25);
         INSERT INTO goals (id, workspace_id, name, target, months, start_month)
             VALUES ('g', 'w', 'Trip', 100, 10, '2999-01');
         INSERT INTO goal_splits (goal_id, member_id, workspace_id, percent) VALUES ('g', 'm', 'w', 100);
         INSERT INTO entries (id, workspace_id, name, amount, kind, due_date, settled) VALUES
             ('late', 'w', 'Rent', 5, 'debt', CURRENT_DATE - 30, FALSE),
             ('done', 'w', 'Paid', 5, 'credit', CURRENT_DATE, TRUE),
             ('foreign', 'other', 'Hidden', 5, 'debt', CURRENT_DATE, FALSE);
         INSERT INTO holdings (id, workspace_id, name, value, change) VALUES ('h', 'w', 'CDB', 9, -1.5);
         INSERT INTO accounts (id, workspace_id, name, kind, balance) VALUES ('c', 'w', 'Card', 'card', -7);
         INSERT INTO net_worth_snapshots (id, workspace_id, date, value) VALUES
             ('s2', 'w', '2026-02-01', 20), ('s1', 'w', '2026-01-01', 10);",
    )
    .execute(&db)
    .await
    .unwrap();

    let data = serde_json::to_value(scope_data(&db, "w", Scope::Household).await.unwrap()).unwrap();

    assert_eq!(data["netWorth"], json!(20));
    assert_eq!(
        data["netWorthHistory"][0],
        json!({"date": "2026-01-01", "value": 10})
    );
    assert_eq!(data["income"], json!(100));
    assert_eq!(data["goals"][0]["split"], json!({"m": 100}));
    assert_eq!(data["goals"][0]["history"], json!([]));
    assert_eq!(data["upcoming"].as_array().unwrap().len(), 1);
    assert!(data["upcoming"][0]["inDays"].as_i64().unwrap() < 0);
    assert_eq!(data["holdings"][0]["change"], json!(-1.5));
    assert_eq!(data["accounts"][0]["kind"], json!("card"));
    assert_eq!(data["members"][0]["surplus"], json!(-15));

    let personal = scope_data(&db, "other", Scope::Personal).await.unwrap();
    assert!(
        serde_json::to_value(personal)
            .unwrap()
            .get("members")
            .is_none()
    );
}
