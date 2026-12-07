use crate::holdings::models::Holding;
use crate::holdings::schemas::{HoldingPatch, NewHolding};
use crate::infra::models::{PREFIX_HOLDING, new_id};
use crate::infra::schemas::AppError;
use sqlx::PgPool;

pub async fn list(db: &PgPool, workspace_id: &str) -> Result<Vec<Holding>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, name, value, change FROM holdings WHERE workspace_id = $1 ORDER BY id",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?)
}

pub async fn create(
    db: &PgPool,
    workspace_id: &str,
    input: NewHolding,
) -> Result<Holding, AppError> {
    Ok(sqlx::query_as(
        "INSERT INTO holdings (id, workspace_id, name, value, change) VALUES ($1, $2, $3, $4, $5)
         RETURNING id, name, value, change",
    )
    .bind(new_id(PREFIX_HOLDING))
    .bind(workspace_id)
    .bind(input.name)
    .bind(input.value)
    .bind(input.change)
    .fetch_one(db)
    .await?)
}

pub async fn update(
    db: &PgPool,
    workspace_id: &str,
    id: &str,
    patch: HoldingPatch,
) -> Result<Holding, AppError> {
    sqlx::query_as(
        "UPDATE holdings SET name = COALESCE($3, name), value = COALESCE($4, value),
             change = COALESCE($5, change)
         WHERE id = $1 AND workspace_id = $2
         RETURNING id, name, value, change",
    )
    .bind(id)
    .bind(workspace_id)
    .bind(patch.name)
    .bind(patch.value)
    .bind(patch.change)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

pub async fn delete(db: &PgPool, workspace_id: &str, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM holdings WHERE id = $1 AND workspace_id = $2")
        .bind(id)
        .bind(workspace_id)
        .execute(db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}
