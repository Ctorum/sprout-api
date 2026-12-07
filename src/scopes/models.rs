use chrono::NaiveDate;
use serde::Serialize;

#[derive(Serialize, sqlx::FromRow)]
pub struct NetWorthSnapshot {
    pub date: NaiveDate,
    pub value: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Cashflow {
    pub income: i64,
    pub expenses: i64,
}
