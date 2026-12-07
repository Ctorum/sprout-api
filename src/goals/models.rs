use crate::goals::progress::Progress;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Goal {
    pub id: String,
    pub name: String,
    pub target: i64,
    pub months: i32,
    pub start: String,
    pub history: Vec<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split: Option<BTreeMap<String, i32>>,
    pub progress: Progress,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Contribution {
    pub month: String,
    pub amount: i64,
}
