use crate::entries::enums::EntryKind;
use chrono::NaiveDate;
use serde::Serialize;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub amount: i64,
    pub kind: EntryKind,
    pub due_date: NaiveDate,
    pub in_days: i32,
    pub confirmed: bool,
    pub settled: bool,
}
