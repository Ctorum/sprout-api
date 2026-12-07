use crate::goals::models::{Contribution, Goal};
use crate::goals::progress;
use crate::goals::schemas::{ContributionInput, CreateGoalInput, UpdateGoalInput};
use crate::infra::models::{
    PREFIX_CONTRIBUTION, PREFIX_GOAL, current_month_index, month_from_index, month_index, new_id,
};
use crate::infra::schemas::AppError;
use sqlx::{PgConnection, PgPool};
use std::collections::{BTreeMap, HashMap};

#[derive(sqlx::FromRow)]
struct GoalRow {
    id: String,
    name: String,
    target: i64,
    months: i32,
    start_month: String,
}

pub async fn list(db: &PgPool, workspace_id: &str) -> Result<Vec<Goal>, AppError> {
    fetch(db, workspace_id, None).await
}

pub async fn get(db: &PgPool, workspace_id: &str, goal_id: &str) -> Result<Goal, AppError> {
    fetch(db, workspace_id, Some(goal_id))
        .await?
        .pop()
        .ok_or(AppError::NotFound)
}

pub async fn create(
    db: &PgPool,
    workspace_id: &str,
    input: CreateGoalInput,
) -> Result<Goal, AppError> {
    let id = new_id(PREFIX_GOAL);
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO goals (id, workspace_id, name, target, months, start_month)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&id)
    .bind(workspace_id)
    .bind(input.name)
    .bind(input.target)
    .bind(input.months)
    .bind(input.start)
    .execute(&mut *tx)
    .await?;
    if let Some(split) = input.split {
        replace_split(&mut tx, workspace_id, &id, &split).await?;
    }
    tx.commit().await?;
    get(db, workspace_id, &id).await
}

pub async fn update(
    db: &PgPool,
    workspace_id: &str,
    goal_id: &str,
    input: UpdateGoalInput,
) -> Result<Goal, AppError> {
    let mut tx = db.begin().await?;
    lock(&mut tx, workspace_id, goal_id).await?;
    if let Some(start) = &input.start {
        let stranded: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM goal_contributions WHERE goal_id = $1 AND month < $2)",
        )
        .bind(goal_id)
        .bind(start)
        .fetch_one(&mut *tx)
        .await?;
        if stranded {
            return Err(AppError::BadRequest(
                "start must not be after the first contribution month".to_string(),
            ));
        }
    }
    sqlx::query(
        "UPDATE goals SET name = COALESCE($2, name), target = COALESCE($3, target),
             months = COALESCE($4, months), start_month = COALESCE($5, start_month)
         WHERE id = $1",
    )
    .bind(goal_id)
    .bind(input.name)
    .bind(input.target)
    .bind(input.months)
    .bind(input.start)
    .execute(&mut *tx)
    .await?;
    if let Some(split) = input.split {
        replace_split(&mut tx, workspace_id, goal_id, &split).await?;
    }
    tx.commit().await?;
    get(db, workspace_id, goal_id).await
}

pub async fn delete(db: &PgPool, workspace_id: &str, goal_id: &str) -> Result<(), AppError> {
    let deleted = sqlx::query("DELETE FROM goals WHERE id = $1 AND workspace_id = $2")
        .bind(goal_id)
        .bind(workspace_id)
        .execute(db)
        .await?;
    match deleted.rows_affected() {
        0 => Err(AppError::NotFound),
        _ => Ok(()),
    }
}

pub async fn contribute(
    db: &PgPool,
    workspace_id: &str,
    goal_id: &str,
    input: ContributionInput,
) -> Result<Goal, AppError> {
    let mut tx = db.begin().await?;
    let start = lock(&mut tx, workspace_id, goal_id).await?;
    let current = month_from_index(current_month_index());
    let month = input.month.unwrap_or_else(|| current.clone());
    if month < start || month > current {
        return Err(AppError::BadRequest(
            "month must be between the goal start and the current month".to_string(),
        ));
    }
    sqlx::query(
        "INSERT INTO goal_contributions (id, workspace_id, goal_id, month, amount)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(new_id(PREFIX_CONTRIBUTION))
    .bind(workspace_id)
    .bind(goal_id)
    .bind(month)
    .bind(input.amount)
    .execute(&mut *tx)
    .await
    .map_err(AppError::on_unique("this month already has a contribution"))?;
    tx.commit().await?;
    get(db, workspace_id, goal_id).await
}

pub async fn contributions(
    db: &PgPool,
    workspace_id: &str,
    goal_id: &str,
) -> Result<Vec<Contribution>, AppError> {
    get(db, workspace_id, goal_id).await?;
    let contributions = sqlx::query_as(
        "SELECT month, amount FROM goal_contributions
         WHERE goal_id = $1 AND workspace_id = $2 ORDER BY month",
    )
    .bind(goal_id)
    .bind(workspace_id)
    .fetch_all(db)
    .await?;
    Ok(contributions)
}

pub async fn replace_contribution(
    db: &PgPool,
    workspace_id: &str,
    goal_id: &str,
    month: &str,
    amount: i64,
) -> Result<Goal, AppError> {
    let mut tx = db.begin().await?;
    lock(&mut tx, workspace_id, goal_id).await?;
    let updated =
        sqlx::query("UPDATE goal_contributions SET amount = $3 WHERE goal_id = $1 AND month = $2")
            .bind(goal_id)
            .bind(month)
            .bind(amount)
            .execute(&mut *tx)
            .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    tx.commit().await?;
    get(db, workspace_id, goal_id).await
}

pub async fn delete_contribution(
    db: &PgPool,
    workspace_id: &str,
    goal_id: &str,
    month: &str,
) -> Result<Goal, AppError> {
    let mut tx = db.begin().await?;
    lock(&mut tx, workspace_id, goal_id).await?;
    let deleted = sqlx::query("DELETE FROM goal_contributions WHERE goal_id = $1 AND month = $2")
        .bind(goal_id)
        .bind(month)
        .execute(&mut *tx)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    tx.commit().await?;
    get(db, workspace_id, goal_id).await
}

async fn lock(
    tx: &mut PgConnection,
    workspace_id: &str,
    goal_id: &str,
) -> Result<String, AppError> {
    sqlx::query_scalar(
        "SELECT start_month FROM goals WHERE id = $1 AND workspace_id = $2 FOR UPDATE",
    )
    .bind(goal_id)
    .bind(workspace_id)
    .fetch_optional(tx)
    .await?
    .ok_or(AppError::NotFound)
}

async fn replace_split(
    tx: &mut PgConnection,
    workspace_id: &str,
    goal_id: &str,
    split: &BTreeMap<String, i32>,
) -> Result<(), AppError> {
    let member_ids: Vec<String> = split.keys().cloned().collect();
    let found =
        sqlx::query("SELECT id FROM members WHERE workspace_id = $1 AND id = ANY($2) FOR SHARE")
            .bind(workspace_id)
            .bind(member_ids)
            .fetch_all(&mut *tx)
            .await?;
    if found.len() != split.len() {
        return Err(AppError::BadRequest(
            "split keys must be members of this household".to_string(),
        ));
    }
    sqlx::query("DELETE FROM goal_splits WHERE goal_id = $1")
        .bind(goal_id)
        .execute(&mut *tx)
        .await?;
    for (member_id, percent) in split {
        sqlx::query(
            "INSERT INTO goal_splits (goal_id, member_id, workspace_id, percent)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(goal_id)
        .bind(member_id)
        .bind(workspace_id)
        .bind(percent)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

async fn fetch(
    db: &PgPool,
    workspace_id: &str,
    goal_id: Option<&str>,
) -> Result<Vec<Goal>, AppError> {
    let rows: Vec<GoalRow> = sqlx::query_as(
        "SELECT id, name, target, months, start_month FROM goals
         WHERE workspace_id = $1 AND ($2::text IS NULL OR id = $2) ORDER BY id",
    )
    .bind(workspace_id)
    .bind(goal_id)
    .fetch_all(db)
    .await?;
    let contributions: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT goal_id, month, amount FROM goal_contributions
         WHERE workspace_id = $1 AND ($2::text IS NULL OR goal_id = $2)",
    )
    .bind(workspace_id)
    .bind(goal_id)
    .fetch_all(db)
    .await?;
    let splits: Vec<(String, String, i32)> = sqlx::query_as(
        "SELECT goal_id, member_id, percent FROM goal_splits
         WHERE workspace_id = $1 AND ($2::text IS NULL OR goal_id = $2)",
    )
    .bind(workspace_id)
    .bind(goal_id)
    .fetch_all(db)
    .await?;

    let mut saved: HashMap<String, Vec<(i32, i64)>> = HashMap::new();
    for (goal_id, month, amount) in contributions {
        let month = month_index(&month)
            .ok_or_else(|| AppError::Internal(format!("bad contribution month: {month}")))?;
        saved.entry(goal_id).or_default().push((month, amount));
    }
    let mut split_by_goal: HashMap<String, BTreeMap<String, i32>> = HashMap::new();
    for (goal_id, member_id, percent) in splits {
        split_by_goal
            .entry(goal_id)
            .or_default()
            .insert(member_id, percent);
    }

    let previous_month = current_month_index() - 1;
    rows.into_iter()
        .map(|row| {
            let start = month_index(&row.start_month).ok_or_else(|| {
                AppError::Internal(format!("bad start month: {}", row.start_month))
            })?;
            let history = history(
                start,
                previous_month,
                saved.get(&row.id).map_or(&[], Vec::as_slice),
            );
            Ok(Goal {
                progress: progress::compute(&row.start_month, row.target, row.months, &history),
                split: split_by_goal.remove(&row.id),
                id: row.id,
                name: row.name,
                target: row.target,
                months: row.months,
                start: row.start_month,
                history,
            })
        })
        .collect()
}

fn history(start: i32, previous_month: i32, contributions: &[(i32, i64)]) -> Vec<i64> {
    let end = contributions
        .iter()
        .map(|&(month, _)| month)
        .fold(previous_month, i32::max);
    (start..=end)
        .map(|month| {
            contributions
                .iter()
                .filter(|&&(contributed, _)| contributed <= month)
                .map(|&(_, amount)| amount)
                .sum()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::history;

    #[test]
    fn history_is_cumulative_through_previous_or_last_contribution_month() {
        assert_eq!(history(10, 12, &[(10, 5), (12, 7)]), [5, 5, 12]);
        assert_eq!(history(10, 11, &[(12, 3)]), [0, 0, 3]);
        assert_eq!(history(10, 9, &[(10, 4)]), [4]);
        assert!(history(10, 9, &[]).is_empty());
    }
}
