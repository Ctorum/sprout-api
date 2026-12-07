use crate::infra::schemas::AppError;
use crate::scopes::enums::Scope;
use crate::scopes::models::{Cashflow, NetWorthSnapshot};
use crate::scopes::schemas::ScopeData;
use crate::{accounts, entries, goals, holdings, household};
use sqlx::PgPool;

pub async fn cashflow(db: &PgPool, workspace_id: &str) -> Result<Cashflow, AppError> {
    Ok(
        sqlx::query_as("SELECT income, expenses FROM workspaces WHERE id = $1")
            .bind(workspace_id)
            .fetch_one(db)
            .await?,
    )
}

pub async fn net_worth_history(
    db: &PgPool,
    workspace_id: &str,
) -> Result<Vec<NetWorthSnapshot>, AppError> {
    Ok(sqlx::query_as(
        "SELECT date, value FROM net_worth_snapshots WHERE workspace_id = $1 ORDER BY date",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?)
}

pub async fn scope_data(
    db: &PgPool,
    workspace_id: &str,
    scope: Scope,
) -> Result<ScopeData, AppError> {
    let Cashflow { income, expenses } = cashflow(db, workspace_id).await?;
    let net_worth_history = net_worth_history(db, workspace_id).await?;
    let goals = goals::services::list(db, workspace_id).await?;
    let members = match scope {
        Scope::Household => {
            Some(household::services::list_members(db, workspace_id, &goals).await?)
        }
        _ => None,
    };

    Ok(ScopeData {
        net_worth: net_worth_history
            .last()
            .map_or(0, |snapshot| snapshot.value),
        net_worth_history,
        income,
        expenses,
        goals,
        upcoming: entries::services::list_upcoming(db, workspace_id).await?,
        holdings: holdings::services::list(db, workspace_id).await?,
        accounts: accounts::services::list(db, workspace_id).await?,
        members,
    })
}
