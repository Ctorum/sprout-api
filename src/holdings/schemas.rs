use crate::infra::schemas::{AppError, Validate};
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
        check_value(self.value)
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
        self.value.map(check_value).transpose()?;
        Ok(())
    }
}

fn clean_name(name: &mut String) -> Result<(), AppError> {
    *name = name.trim().to_string();
    if name.is_empty() || name.contains('\0') {
        return Err(AppError::BadRequest("name must not be empty".to_string()));
    }
    Ok(())
}

fn check_value(value: i64) -> Result<(), AppError> {
    if value < 0 {
        return Err(AppError::BadRequest(
            "value must not be negative".to_string(),
        ));
    }
    Ok(())
}
