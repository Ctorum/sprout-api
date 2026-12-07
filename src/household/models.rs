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
    #[serde(skip)]
    pub user_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberView {
    #[serde(flatten)]
    pub member: Member,
    pub linked: bool,
    pub is_you: bool,
}
#[derive(Serialize, sqlx::FromRow)]
pub struct Invite {
    pub code: String,
}
