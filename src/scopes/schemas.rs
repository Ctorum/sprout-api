use crate::accounts::models::Account;
use crate::entries::models::Entry;
use crate::goals::models::Goal;
use crate::holdings::models::Holding;
use crate::household::models::Member;
use crate::scopes::enums::Scope;
use crate::scopes::models::NetWorthSnapshot;
use serde::Serialize;

#[derive(Serialize)]
pub struct ScopeSummary {
    pub id: Scope,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopeData {
    pub net_worth: i64,
    pub net_worth_history: Vec<NetWorthSnapshot>,
    pub income: i64,
    pub expenses: i64,
    pub goals: Vec<Goal>,
    pub upcoming: Vec<Entry>,
    pub holdings: Vec<Holding>,
    pub accounts: Vec<Account>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<Member>>,
}
