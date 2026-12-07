use crate::goals::models::Goal;
use crate::goals::progress;
use crate::household::models::Member;
use crate::infra::schemas::AppError;
use sqlx::PgPool;

pub async fn list_members(
    db: &PgPool,
    workspace_id: &str,
    goals: &[Goal],
) -> Result<Vec<Member>, AppError> {
    let mut members: Vec<Member> = sqlx::query_as(
        "SELECT id, name, income, expenses, income - expenses AS surplus
         FROM members WHERE workspace_id = $1 ORDER BY id",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;
    let puts = progress::member_puts(goals);
    for member in &mut members {
        member.put = puts.get(&member.id).copied().unwrap_or(0);
    }
    Ok(members)
}
