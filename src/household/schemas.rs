use crate::infra::schemas::{AppError, Validate};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct MemberInput {
    pub name: String,
    pub income: i64,
    pub expenses: i64,
}

impl Validate for MemberInput {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name = self.name.trim().to_string();
        check(Some(&self.name), Some(self.income), Some(self.expenses))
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
        self.name = self.name.take().map(|name| name.trim().to_string());
        check(self.name.as_deref(), self.income, self.expenses)
    }
}

fn check(name: Option<&str>, income: Option<i64>, expenses: Option<i64>) -> Result<(), AppError> {
    let invalid = |detail: &str| Err(AppError::BadRequest(detail.to_string()));
    if name.is_some_and(str::is_empty) {
        return invalid("name must not be empty");
    }
    if [income, expenses].into_iter().flatten().any(|v| v < 0) {
        return invalid("income and expenses must not be negative");
    }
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
