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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashCycle {
    pub receivable_days: i32,
    pub payable_days: i32,
    pub gap_days: i32,
    pub cash_needed: i64,
}

impl CashCycle {
    pub fn new(receivable_days: i32, payable_days: i32, expenses: i64) -> Self {
        let gap_days = receivable_days - payable_days;
        Self {
            receivable_days,
            payable_days,
            gap_days,
            cash_needed: (i64::from(gap_days.max(0)) * expenses + 29) / 30,
        }
    }
}
