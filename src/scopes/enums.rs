use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Personal,
    Household,
    Company,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Scope::Personal, Scope::Household, Scope::Company];

    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Personal => "personal",
            Scope::Household => "household",
            Scope::Company => "company",
        }
    }

    pub fn parse(value: &str) -> Option<Scope> {
        Scope::ALL.into_iter().find(|scope| scope.as_str() == value)
    }
}
