use crate::accounts::models::Account;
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
