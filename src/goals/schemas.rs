use crate::infra::models::month_index;
use crate::infra::schemas::{AppError, Validate};
use serde::Deserialize;
use std::collections::BTreeMap;

const MAX_MONEY: i64 = 1_000_000_000_000_000;

#[derive(Deserialize)]
pub struct CreateGoalInput {
    pub name: String,
    pub target: i64,
    pub months: i32,
    pub start: String,
    pub split: Option<BTreeMap<String, i32>>,
}

impl Validate for CreateGoalInput {
    fn validate(&mut self) -> Result<(), AppError> {
        check_name(&mut self.name)?;
        check_money("target", self.target)?;
        check_months(self.months)?;
        check_month("start", &self.start)?;
        self.split.as_ref().map_or(Ok(()), check_split)
    }
}

#[derive(Deserialize)]
pub struct UpdateGoalInput {
    pub name: Option<String>,
    pub target: Option<i64>,
    pub months: Option<i32>,
    pub start: Option<String>,
    pub split: Option<BTreeMap<String, i32>>,
}

impl Validate for UpdateGoalInput {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name.as_mut().map_or(Ok(()), check_name)?;
        self.target
            .map_or(Ok(()), |target| check_money("target", target))?;
        self.months.map_or(Ok(()), check_months)?;
        self.start
            .as_ref()
            .map_or(Ok(()), |start| check_month("start", start))?;
        self.split.as_ref().map_or(Ok(()), check_split)
    }
}

#[derive(Deserialize)]
pub struct ContributionInput {
    pub amount: i64,
    pub month: Option<String>,
}

impl Validate for ContributionInput {
    fn validate(&mut self) -> Result<(), AppError> {
        check_money("amount", self.amount)?;
        self.month
            .as_ref()
            .map_or(Ok(()), |month| check_month("month", month))
    }
}

fn invalid(detail: impl Into<String>) -> Result<(), AppError> {
    Err(AppError::BadRequest(detail.into()))
}

fn check_name(name: &mut String) -> Result<(), AppError> {
    *name = name.trim().to_string();
    if name.is_empty() {
        return invalid("name must not be empty");
    }
    Ok(())
}

fn check_money(field: &str, value: i64) -> Result<(), AppError> {
    if !(1..=MAX_MONEY).contains(&value) {
        return invalid(format!("{field} must be between 1 and {MAX_MONEY}"));
    }
    Ok(())
}

fn check_months(months: i32) -> Result<(), AppError> {
    if !(1..=600).contains(&months) {
        return invalid("months must be between 1 and 600");
    }
    Ok(())
}

fn check_month(field: &str, month: &str) -> Result<(), AppError> {
    if month_index(month).is_none() {
        return invalid(format!("{field} must be a YYYY-MM month"));
    }
    Ok(())
}

fn check_split(split: &BTreeMap<String, i32>) -> Result<(), AppError> {
    let total: i64 = split.values().map(|&percent| i64::from(percent)).sum();
    let positive = split.values().all(|&percent| percent > 0);
    if !split.is_empty() && (!positive || total != 100) {
        return invalid("split percents must be positive and sum to 100");
    }
    Ok(())
}
