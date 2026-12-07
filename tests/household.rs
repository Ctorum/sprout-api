mod common;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::{TestUser, register, send, test_app, workspace_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;

const MEMBERS: &str = "/scopes/household/members";
const INVITE: &str = "/scopes/household/invite";
const JOIN: &str = "/scopes/household/join";
const LEAVE: &str = "/scopes/household/leave";

async fn call(
    app: &Router,
    user: &TestUser,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    send(app, method, uri, Some(&user.token), body).await
}

async fn members(app: &Router, user: &TestUser) -> Vec<Value> {
    let (status, body) = call(app, user, Method::GET, MEMBERS, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["data"].as_array().unwrap().clone()
}

async fn add_member(app: &Router, user: &TestUser, name: &str) -> String {
    let input = json!({"name": name, "income": 10, "expenses": 4});
    let (status, body) = call(app, user, Method::POST, MEMBERS, Some(input)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["surplus"], json!(6));
    body["data"]["id"].as_str().unwrap().to_string()
}

async fn invite_code(app: &Router, user: &TestUser) -> String {
    let (status, body) = call(app, user, Method::GET, INVITE, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["data"]["code"].as_str().unwrap().to_string()
}

async fn join(app: &Router, user: &TestUser, code: &str) -> StatusCode {
    let input = json!({"code": code});
    call(app, user, Method::POST, JOIN, Some(input)).await.0
}

async fn leave(app: &Router, user: &TestUser) -> StatusCode {
    call(app, user, Method::POST, LEAVE, None).await.0
}

#[sqlx::test]
async fn members_crud_validation_and_isolation(db: PgPool) {
    let app = test_app(db);
    let ana = register(&app, "a@x.io").await;
    let bia = register(&app, "b@x.io").await;
    let id = add_member(&app, &ana, " Kid ").await;
    let uri = format!("{MEMBERS}/{id}");

    let patch = json!({"income": 20});
    let (status, body) = call(&app, &ana, Method::PATCH, &uri, Some(patch.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["data"],
        json!({
            "id": id, "name": "Kid", "income": 20, "expenses": 4, "surplus": 16, "put": 0,
            "linked": false, "isYou": false
        })
    );

    for bad in [
        json!({"name": " "}),
        json!({"income": -1}),
        json!({"expenses": -1}),
    ] {
        let (status, _) = call(&app, &ana, Method::PATCH, &uri, Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    let (status, _) = call(&app, &bia, Method::PATCH, &uri, Some(patch)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = call(&app, &bia, Method::DELETE, &uri, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    for (method, path) in [
        (Method::GET, "members"),
        (Method::GET, "invite"),
        (Method::POST, "leave"),
    ] {
        let uri = format!("/scopes/personal/{path}");
        let (status, _) = call(&app, &ana, method, &uri, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
    }

    let own = members(&app, &ana).await[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, _) = call(
        &app,
        &ana,
        Method::DELETE,
        &format!("{MEMBERS}/{own}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn other_scopes_are_404_before_the_body_is_checked(db: PgPool) {
    let app = test_app(db);
    let ana = register(&app, "a@x.io").await;
    for (method, uri) in [
        (Method::POST, "/scopes/personal/members"),
        (Method::PATCH, "/scopes/personal/members/x"),
        (Method::POST, "/scopes/company/join"),
    ] {
        let (status, _) = call(&app, &ana, method, uri, Some(json!({"income": -1}))).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
    }
}

#[sqlx::test]
async fn deleting_a_member_clears_only_the_splits_it_was_in(db: PgPool) {
    let app = test_app(db.clone());
    let ana = register(&app, "a@x.io").await;
    let own = members(&app, &ana).await[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let kid = add_member(&app, &ana, "Kid").await;
    let workspace = workspace_id(&db, &ana, "household").await;
    for (goal, splits) in [
        ("goal_a", vec![(&own, 60), (&kid, 40)]),
        ("goal_b", vec![(&own, 100)]),
    ] {
        sqlx::query(
            "INSERT INTO goals (id, workspace_id, name, target, months, start_month)
             VALUES ($1, $2, 'G', 100, 10, '2026-01')",
        )
        .bind(goal)
        .bind(&workspace)
        .execute(&db)
        .await
        .unwrap();
        for (member, percent) in splits {
            sqlx::query("INSERT INTO goal_splits VALUES ($1, $2, $3, $4)")
                .bind(goal)
                .bind(member)
                .bind(&workspace)
                .bind(percent)
                .execute(&db)
                .await
                .unwrap();
        }
    }

    let (status, _) = call(
        &app,
        &ana,
        Method::DELETE,
        &format!("{MEMBERS}/{kid}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let left: Vec<String> = sqlx::query_scalar("SELECT goal_id FROM goal_splits")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(left, ["goal_b"]);
}

#[sqlx::test]
async fn join_grants_household_only_and_leave_revokes_it(db: PgPool) {
    let app = test_app(db);
    let ana = register(&app, "a@x.io").await;
    let bia = register(&app, "b@x.io").await;
    add_member(&app, &ana, "Ana kid").await;
    add_member(&app, &bia, "Bia kid").await;

    let code = invite_code(&app, &ana).await;
    assert_eq!(code.len(), 32);
    assert_eq!(invite_code(&app, &ana).await, code);
    assert_eq!(join(&app, &ana, &code).await, StatusCode::CONFLICT);
    assert_eq!(join(&app, &bia, "nope").await, StatusCode::NOT_FOUND);
    assert_eq!(leave(&app, &bia).await, StatusCode::CONFLICT);

    assert_eq!(join(&app, &bia, &code).await, StatusCode::OK);
    assert_eq!(join(&app, &bia, &code).await, StatusCode::CONFLICT);
    let seen_by_bia = members(&app, &bia).await;
    let seen_by_ana = members(&app, &ana).await;
    assert_eq!(seen_by_ana.len(), 3);
    for (index, linked, ana_is_it, bia_is_it) in [
        (0, true, true, false),
        (1, false, false, false),
        (2, true, false, true),
    ] {
        assert_eq!(seen_by_bia[index]["id"], seen_by_ana[index]["id"]);
        assert_eq!(seen_by_ana[index]["linked"], json!(linked));
        assert_eq!(seen_by_ana[index]["isYou"], json!(ana_is_it));
        assert_eq!(seen_by_bia[index]["isYou"], json!(bia_is_it));
    }
    let (_, body) = call(&app, &bia, Method::GET, "/scopes/personal", None).await;
    assert_eq!(body["data"]["accounts"], json!([]));

    assert_eq!(leave(&app, &bia).await, StatusCode::OK);
    let own = members(&app, &bia).await;
    assert_eq!(own.len(), 2);
    assert_eq!(own[1]["name"], json!("Bia kid"));

    assert_eq!(join(&app, &bia, &code).await, StatusCode::NOT_FOUND);
    let left_behind = members(&app, &ana).await;
    assert_eq!(left_behind.len(), 3);
    let ghost = left_behind[2]["id"].as_str().unwrap();
    let (status, _) = call(
        &app,
        &ana,
        Method::DELETE,
        &format!("{MEMBERS}/{ghost}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn switching_households_leaves_the_previous_one(db: PgPool) {
    let app = test_app(db.clone());
    let ana = register(&app, "a@x.io").await;
    let bia = register(&app, "b@x.io").await;
    let caio = register(&app, "c@x.io").await;
    let first = invite_code(&app, &ana).await;
    let second = invite_code(&app, &bia).await;

    assert_eq!(join(&app, &caio, &first).await, StatusCode::OK);
    assert_eq!(join(&app, &caio, &second).await, StatusCode::OK);

    let linked: i64 =
        sqlx::query_scalar("SELECT count(*) FROM members WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace_id(&db, &ana, "household").await)
            .bind(&caio.id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(linked, 0);
    assert_ne!(invite_code(&app, &ana).await, first);
}

#[sqlx::test]
async fn only_the_owner_invites_and_removes_users(db: PgPool) {
    let app = test_app(db);
    let ana = register(&app, "a@x.io").await;
    let bia = register(&app, "b@x.io").await;
    let caio = register(&app, "c@x.io").await;
    let code = invite_code(&app, &ana).await;
    assert_eq!(join(&app, &bia, &code).await, StatusCode::OK);
    assert_eq!(join(&app, &caio, &code).await, StatusCode::OK);

    let (status, _) = call(&app, &bia, Method::GET, INVITE, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let listed = members(&app, &ana).await;
    let uri = |index: usize| format!("{MEMBERS}/{}", listed[index]["id"].as_str().unwrap());
    for (user, index, expected) in [
        (&bia, 0, StatusCode::CONFLICT),
        (&bia, 1, StatusCode::CONFLICT),
        (&bia, 2, StatusCode::FORBIDDEN),
        (&ana, 0, StatusCode::CONFLICT),
        (&ana, 1, StatusCode::OK),
    ] {
        let (status, body) = call(&app, user, Method::DELETE, &uri(index), None).await;
        assert_eq!(status, expected, "{index} {body}");
    }

    assert_eq!(members(&app, &ana).await.len(), 2);
    let own = members(&app, &bia).await;
    assert_eq!(own.len(), 1);
    assert_eq!(own[0]["isYou"], json!(true));
    assert_eq!(join(&app, &bia, &code).await, StatusCode::NOT_FOUND);
    assert_eq!(leave(&app, &bia).await, StatusCode::CONFLICT);
    assert_eq!(members(&app, &caio).await.len(), 2);
}

#[sqlx::test]
async fn guests_swapping_households_at_once_do_not_deadlock(db: PgPool) {
    let app = test_app(db.clone());
    let ana = register(&app, "a@x.io").await;
    let bia = register(&app, "b@x.io").await;
    let cai = register(&app, "c@x.io").await;
    let dan = register(&app, "d@x.io").await;
    let ana_code = invite_code(&app, &ana).await;
    let bia_code = invite_code(&app, &bia).await;
    assert_eq!(join(&app, &cai, &ana_code).await, StatusCode::OK);
    assert_eq!(join(&app, &dan, &bia_code).await, StatusCode::OK);

    let mut gate = db.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM invite_codes FOR UPDATE")
        .execute(&mut *gate)
        .await
        .unwrap();
    let open_gate = async {
        for _ in 0..500 {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(&db)
            .await
            .unwrap();
            if waiting == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        gate.commit().await.unwrap();
    };
    let (first, second, ()) = tokio::join!(
        join(&app, &cai, &bia_code),
        join(&app, &dan, &ana_code),
        open_gate
    );

    let mut statuses = [first, second];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::NOT_FOUND]);
}
