use chrono::NaiveDate;
use serde::Serialize;

#[derive(Serialize)]
pub struct Plan {
    pub surplus: i64,
    pub needed: i64,
    pub gap: i64,
    pub goals: Vec<PlannedGoal>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedGoal {
    pub id: String,
    pub name: String,
    pub needed: i64,
    pub funded: i64,
    pub months_slip: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowWindow {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub confirmed_in: i64,
    pub expected_in: i64,
    pub out: i64,
}
