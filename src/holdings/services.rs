use crate::holdings::models::Holding;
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
