use serde::Serialize;

#[derive(Serialize, sqlx::FromRow)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub income: i64,
    pub expenses: i64,
    pub surplus: i64,
    #[sqlx(default)]
    pub put: i64,
}
#[derive(Serialize, sqlx::FromRow)]
pub struct Invite {
    pub code: String,
}
