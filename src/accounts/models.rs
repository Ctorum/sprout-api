use crate::accounts::enums::AccountKind;
use serde::Serialize;

#[derive(Serialize, sqlx::FromRow)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
    pub balance: i64,
}
