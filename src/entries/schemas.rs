use crate::entries::enums::EntryKind;
use crate::infra::schemas::{AppError, Validate, check_money, clean_name};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewEntry {
    pub name: String,
    pub amount: i64,
    pub kind: EntryKind,
    pub due_date: NaiveDate,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default)]
    pub settled: bool,
}

impl Validate for NewEntry {
    fn validate(&mut self) -> Result<(), AppError> {
        clean_name(&mut self.name)?;
        check_money("amount", self.amount, 1)?;
        check_due_date(self.due_date)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryPatch {
    pub name: Option<String>,
    pub amount: Option<i64>,
    pub kind: Option<EntryKind>,
    pub due_date: Option<NaiveDate>,
    pub confirmed: Option<bool>,
    pub settled: Option<bool>,
}

impl Validate for EntryPatch {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name.as_mut().map(clean_name).transpose()?;
        self.amount
            .map(|amount| check_money("amount", amount, 1))
            .transpose()?;
        self.due_date.map(check_due_date).transpose()?;
        Ok(())
    }
}

fn check_due_date(date: NaiveDate) -> Result<(), AppError> {
    if !(1900..3000).contains(&date.year()) {
        return Err(AppError::BadRequest("dueDate is out of range".to_string()));
    }
    Ok(())
}
