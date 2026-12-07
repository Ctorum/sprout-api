use crate::entries::models::Entry;
use crate::entries::schemas::{EntryPatch, NewEntry};
use crate::infra::models::{PREFIX_ENTRY, new_id, today};
use crate::infra::schemas::AppError;
use sqlx::PgPool;

pub async fn list(db: &PgPool, workspace_id: &str) -> Result<Vec<Entry>, AppError> {
    fetch(db, workspace_id, true).await
}

pub async fn list_upcoming(db: &PgPool, workspace_id: &str) -> Result<Vec<Entry>, AppError> {
    fetch(db, workspace_id, false).await
}

async fn fetch(
    db: &PgPool,
    workspace_id: &str,
    include_settled: bool,
) -> Result<Vec<Entry>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, name, amount, kind, due_date, due_date - $2::date AS in_days, confirmed, settled
         FROM entries WHERE workspace_id = $1 AND ($3 OR NOT settled) ORDER BY due_date, id",
    )
    .bind(workspace_id)
    .bind(today())
    .bind(include_settled)
    .fetch_all(db)
    .await?)
}

pub async fn create(db: &PgPool, workspace_id: &str, input: NewEntry) -> Result<Entry, AppError> {
    Ok(sqlx::query_as(
        "INSERT INTO entries (id, workspace_id, name, amount, kind, due_date, confirmed, settled)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, name, amount, kind, due_date, due_date - $9::date AS in_days, confirmed, settled",
    )
    .bind(new_id(PREFIX_ENTRY))
    .bind(workspace_id)
    .bind(input.name)
    .bind(input.amount)
    .bind(input.kind)
    .bind(input.due_date)
    .bind(input.confirmed)
    .bind(input.settled)
    .bind(today())
    .fetch_one(db)
    .await?)
}

pub async fn update(
    db: &PgPool,
    workspace_id: &str,
    id: &str,
    patch: EntryPatch,
) -> Result<Entry, AppError> {
    sqlx::query_as(
        "UPDATE entries SET name = COALESCE($3, name), amount = COALESCE($4, amount),
             kind = COALESCE($5, kind), due_date = COALESCE($6, due_date),
             confirmed = COALESCE($7, confirmed), settled = COALESCE($8, settled)
         WHERE id = $1 AND workspace_id = $2
         RETURNING id, name, amount, kind, due_date, due_date - $9::date AS in_days, confirmed, settled",
    )
    .bind(id)
    .bind(workspace_id)
    .bind(patch.name)
    .bind(patch.amount)
    .bind(patch.kind)
    .bind(patch.due_date)
    .bind(patch.confirmed)
    .bind(patch.settled)
    .bind(today())
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

pub async fn delete(db: &PgPool, workspace_id: &str, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM entries WHERE id = $1 AND workspace_id = $2")
        .bind(id)
        .bind(workspace_id)
        .execute(db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}
