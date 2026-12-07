use crate::entries::models::Entry;
use crate::infra::models::today;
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
