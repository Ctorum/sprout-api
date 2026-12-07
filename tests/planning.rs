mod common;

use axum::http::{Method, StatusCode};
use chrono::Days;
use common::{register, send, test_app, workspace_id};
use serde_json::json;
use sprout_api::infra::models::today;
use sqlx::PgPool;

#[sqlx::test]
async fn plan_funds_nearest_deadline_first(db: PgPool) {
    let app = test_app(db.clone());
    let user = register(&app, "a@x.io").await;
    let workspace = workspace_id(&db, &user, "personal").await;
    sqlx::query("UPDATE workspaces SET income = 150, expenses = 20 WHERE id = $1")
        .bind(&workspace)
        .execute(&db)
        .await
        .unwrap();
    for (id, target, months) in [
        ("a_far", 1000, 20),
        ("b_near", 400, 4),
        ("c_mid", 600, 10),
        ("d_done", 5, 1),
    ] {
        sqlx::query(
            "INSERT INTO goals (id, workspace_id, name, target, months, start_month)
             VALUES ($1, $2, $1, $3, $4, '2999-01')",
        )
        .bind(id)
        .bind(&workspace)
        .bind(i64::from(target))
        .bind(months)
        .execute(&db)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO goal_contributions (id, workspace_id, goal_id, month, amount)
         VALUES ('x', $1, 'd_done', '2999-01', 5)",
    )
    .bind(&workspace)
    .execute(&db)
    .await
    .unwrap();

    let (status, body) = send(
        &app,
        Method::GET,
        "/scopes/personal/plan",
        Some(&user.token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"],
        json!({"surplus": 130, "needed": 210, "gap": 80, "goals": [
            {"id": "b_near", "name": "b_near", "needed": 100, "funded": 100, "monthsSlip": 0},
            {"id": "c_mid", "name": "c_mid", "needed": 60, "funded": 30, "monthsSlip": 10},
            {"id": "a_far", "name": "a_far", "needed": 50, "funded": 0, "monthsSlip": null},
        ]})
    );

    sqlx::query("UPDATE workspaces SET income = 0 WHERE id = $1")
        .bind(&workspace)
        .execute(&db)
        .await
        .unwrap();
    let (_, body) = send(
        &app,
        Method::GET,
        "/scopes/personal/plan",
        Some(&user.token),
        None,
    )
    .await;
    assert_eq!(body["data"]["gap"], json!(230));
    assert_eq!(body["data"]["goals"][0]["funded"], json!(0));
}

#[sqlx::test]
async fn flow_buckets_unsettled_entries(db: PgPool) {
    let app = test_app(db.clone());
    let user = register(&app, "a@x.io").await;
    let workspace = workspace_id(&db, &user, "company").await;
    for (index, (days, amount, kind, confirmed, settled)) in [
        (-40, 1, "debt", false, false),
        (0, 2, "credit", true, false),
        (7, 4, "credit", false, false),
        (8, 8, "invest", false, false),
        (14, 16, "debt", true, false),
        (15, 32, "credit", true, false),
        (21, 64, "credit", false, false),
        (22, 128, "debt", false, false),
        (30, 256, "invest", false, false),
        (31, 512, "debt", false, false),
        (1, 1024, "debt", false, true),
    ]
    .into_iter()
    .enumerate()
    {
        sqlx::query(
            "INSERT INTO entries (id, workspace_id, name, amount, kind, due_date, confirmed, settled)
             VALUES ($1, $2, 'e', $3, $4, $5::date + $6, $7, $8)",
        )
        .bind(format!("e{index}"))
        .bind(&workspace)
        .bind(i64::from(amount))
        .bind(kind)
        .bind(today())
        .bind(days)
        .bind(confirmed)
        .bind(settled)
        .execute(&db)
        .await
        .unwrap();
    }

    let (status, body) = send(
        &app,
        Method::GET,
        "/scopes/company/flow",
        Some(&user.token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let window = |from, to, confirmed_in: i64, expected_in: i64, out: i64| {
        json!({
            "from": today() + Days::new(from),
            "to": today() + Days::new(to),
            "confirmedIn": confirmed_in,
            "expectedIn": expected_in,
            "out": out,
        })
    };
    assert_eq!(
        body["data"],
        json!([
            window(0, 7, 2, 4, 1),
            window(8, 14, 0, 0, 24),
            window(15, 21, 32, 64, 0),
            window(22, 30, 0, 0, 384),
        ])
    );
}
