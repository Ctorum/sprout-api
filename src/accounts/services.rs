use crate::accounts::models::Account;
use crate::accounts::schemas::{AccountPatch, NewAccount};
use crate::infra::models::{PREFIX_ACCOUNT, new_id};
use crate::infra::schemas::AppError;
use sqlx::PgPool;

pub async fn list(db: &PgPool, workspace_id: &str) -> Result<Vec<Account>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, name, kind, balance FROM accounts WHERE workspace_id = $1 ORDER BY id",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?)
}

pub async fn create(
    db: &PgPool,
    workspace_id: &str,
    input: NewAccount,
) -> Result<Account, AppError> {
    Ok(sqlx::query_as(
        "INSERT INTO accounts (id, workspace_id, name, kind, balance) VALUES ($1, $2, $3, $4, $5)
         RETURNING id, name, kind, balance",
    )
    .bind(new_id(PREFIX_ACCOUNT))
    .bind(workspace_id)
    .bind(input.name)
    .bind(input.kind)
    .bind(input.balance)
    .fetch_one(db)
    .await?)
}

pub async fn update(
    db: &PgPool,
    workspace_id: &str,
    id: &str,
    patch: AccountPatch,
) -> Result<Account, AppError> {
    sqlx::query_as(
        "UPDATE accounts SET name = COALESCE($3, name), kind = COALESCE($4, kind),
             balance = COALESCE($5, balance)
         WHERE id = $1 AND workspace_id = $2
         RETURNING id, name, kind, balance",
    )
    .bind(id)
    .bind(workspace_id)
    .bind(patch.name)
    .bind(patch.kind)
    .bind(patch.balance)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

pub async fn delete(db: &PgPool, workspace_id: &str, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM accounts WHERE id = $1 AND workspace_id = $2")
        .bind(id)
        .bind(workspace_id)
        .execute(db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}
