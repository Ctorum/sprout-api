use crate::infra::schemas::{AppError, Validate, check_money, clean_name};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct NewHolding {
    pub name: String,
    pub value: i64,
    pub change: f64,
}

impl Validate for NewHolding {
    fn validate(&mut self) -> Result<(), AppError> {
        clean_name(&mut self.name)?;
        check_money("value", self.value, 0)?;
        check_change(self.change)
    }
}

#[derive(Deserialize)]
pub struct HoldingPatch {
    pub name: Option<String>,
    pub value: Option<i64>,
    pub change: Option<f64>,
}

impl Validate for HoldingPatch {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name.as_mut().map(clean_name).transpose()?;
        self.value
            .map(|value| check_money("value", value, 0))
            .transpose()?;
        self.change.map(check_change).transpose()?;
        Ok(())
    }
}

fn check_change(change: f64) -> Result<(), AppError> {
    if !(-1e9..=1e9).contains(&change) {
        return Err(AppError::BadRequest("change is out of range".to_string()));
    }
    Ok(())
}
