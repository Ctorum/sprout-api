use crate::infra::schemas::{AppError, Validate, check_money, clean_name};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct MemberInput {
    pub name: String,
    pub income: i64,
    pub expenses: i64,
}

impl Validate for MemberInput {
    fn validate(&mut self) -> Result<(), AppError> {
        clean_name(&mut self.name)?;
        check(Some(self.income), Some(self.expenses))
    }
}

#[derive(Deserialize)]
pub struct MemberPatch {
    pub name: Option<String>,
    pub income: Option<i64>,
    pub expenses: Option<i64>,
}

impl Validate for MemberPatch {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name.as_mut().map(clean_name).transpose()?;
        check(self.income, self.expenses)
    }
}

fn check(income: Option<i64>, expenses: Option<i64>) -> Result<(), AppError> {
    income
        .map(|value| check_money("income", value, 0))
        .transpose()?;
    expenses
        .map(|value| check_money("expenses", value, 0))
        .transpose()?;
    Ok(())
}

#[derive(Deserialize)]
pub struct JoinInput {
    pub code: String,
}

impl Validate for JoinInput {
    fn validate(&mut self) -> Result<(), AppError> {
        self.code = self.code.trim().to_string();
        Ok(())
    }
}
