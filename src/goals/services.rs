use crate::goals::models::Goal;
use crate::goals::progress;
use crate::infra::models::{current_month_index, month_index};
use crate::infra::schemas::AppError;
use sqlx::PgPool;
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
    let rows: Vec<GoalRow> = sqlx::query_as(
        "SELECT id, name, target, months, start_month FROM goals WHERE workspace_id = $1 ORDER BY id",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;
    let contributions: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT goal_id, month, amount FROM goal_contributions WHERE workspace_id = $1 ORDER BY month",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;
    let splits: Vec<(String, String, i32)> = sqlx::query_as(
        "SELECT goal_id, member_id, percent FROM goal_splits WHERE workspace_id = $1",
    )
    .bind(workspace_id)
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
