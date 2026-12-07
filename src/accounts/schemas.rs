use crate::accounts::enums::AccountKind;
use crate::infra::schemas::{AppError, Validate};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct NewAccount {
    pub name: String,
    pub kind: AccountKind,
    pub balance: i64,
}

impl Validate for NewAccount {
    fn validate(&mut self) -> Result<(), AppError> {
        clean_name(&mut self.name)
    }
}

#[derive(Deserialize)]
pub struct AccountPatch {
    pub name: Option<String>,
    pub kind: Option<AccountKind>,
    pub balance: Option<i64>,
}

impl Validate for AccountPatch {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name.as_mut().map(clean_name).transpose()?;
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
