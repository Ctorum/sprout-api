use crate::accounts::enums::AccountKind;
use crate::infra::schemas::{AppError, MAX_MONEY, Validate, check_money, clean_name};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct NewAccount {
    pub name: String,
    pub kind: AccountKind,
    pub balance: i64,
}

impl Validate for NewAccount {
    fn validate(&mut self) -> Result<(), AppError> {
        clean_name(&mut self.name)?;
        check_money("balance", self.balance, -MAX_MONEY)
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
        self.balance
            .map(|balance| check_money("balance", balance, -MAX_MONEY))
            .transpose()?;
        Ok(())
    }
}
