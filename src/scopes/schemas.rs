use crate::accounts::models::Account;
use crate::entries::models::Entry;
use crate::goals::models::Goal;
use crate::holdings::models::Holding;
use crate::household::models::Member;
use crate::infra::models::today;
use crate::infra::schemas::{AppError, MAX_MONEY, Validate, check_money};
use crate::scopes::enums::Scope;
use crate::scopes::models::{CashCycle, NetWorthSnapshot};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct ScopeSummary {
    pub id: Scope,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopeData {
    pub net_worth: i64,
    pub net_worth_history: Vec<NetWorthSnapshot>,
    pub income: i64,
    pub expenses: i64,
    pub goals: Vec<Goal>,
    pub upcoming: Vec<Entry>,
    pub holdings: Vec<Holding>,
    pub accounts: Vec<Account>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<Member>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cash_cycle: Option<CashCycle>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashCyclePatch {
    pub receivable_days: Option<i32>,
    pub payable_days: Option<i32>,
}

impl Validate for CashCyclePatch {
    fn validate(&mut self) -> Result<(), AppError> {
        for (field, value) in [
            ("receivableDays", self.receivable_days),
            ("payableDays", self.payable_days),
        ] {
            if value.is_some_and(|days| !(0..=365).contains(&days)) {
                return Err(AppError::BadRequest(format!(
                    "{field} must be between 0 and 365"
                )));
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
pub struct CashflowPatch {
    pub income: Option<i64>,
    pub expenses: Option<i64>,
}

impl Validate for CashflowPatch {
    fn validate(&mut self) -> Result<(), AppError> {
        self.income
            .map(|value| check_money("income", value, 0))
            .transpose()?;
        self.expenses
            .map(|value| check_money("expenses", value, 0))
            .transpose()?;
        Ok(())
    }
}

#[derive(Deserialize)]
pub struct SnapshotInput {
    pub value: i64,
    pub date: Option<NaiveDate>,
}

impl Validate for SnapshotInput {
    fn validate(&mut self) -> Result<(), AppError> {
        check_money("value", self.value, -MAX_MONEY)?;
        let latest = today().succ_opt().unwrap_or_else(today);
        if self
            .date
            .is_some_and(|date| date.year() < 1900 || date > latest)
        {
            return Err(AppError::BadRequest("date is out of range".to_string()));
        }
        Ok(())
    }
}
