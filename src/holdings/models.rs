use serde::Serialize;

#[derive(Serialize, sqlx::FromRow)]
pub struct Holding {
    pub id: String,
    pub name: String,
    pub value: i64,
    pub change: f64,
}
