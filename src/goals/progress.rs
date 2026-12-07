use crate::goals::models::Goal;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub saved: i64,
    pub share: f64,
    pub plan: Vec<f64>,
    pub ahead_months: i64,
    pub monthly_needed: i64,
    pub months_left: i64,
    pub deadline: String,
    pub overdue: bool,
    pub pace: f64,
    pub arrival: Option<String>,
    pub skip_arrival: Option<String>,
}

pub fn compute(_start: &str, _target: i64, _months: i32, _history: &[i64]) -> Progress {
    Progress::default()
}

pub fn member_puts(_goals: &[Goal]) -> HashMap<String, i64> {
    HashMap::new()
}
