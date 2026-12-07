use crate::auth::models::User;
use crate::infra::schemas::{AppError, Validate};
use serde::{Deserialize, Serialize};

const MIN_PASSWORD_LEN: usize = 8;

#[derive(Deserialize)]
pub struct RegisterInput {
    pub name: String,
    pub email: String,
    pub password: String,
}

impl Validate for RegisterInput {
    fn validate(&mut self) -> Result<(), AppError> {
        self.name = self.name.trim().to_string();
        self.email = normalize_email(&self.email);
        let invalid = |detail: &str| Err(AppError::BadRequest(detail.to_string()));
        if self.name.is_empty() {
            return invalid("name must not be empty");
        }
        let well_formed = self
            .email
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty());
        if !well_formed {
            return invalid("email is not valid");
        }
        if self.password.chars().count() < MIN_PASSWORD_LEN {
            return invalid("password must have at least 8 characters");
        }
        Ok(())
    }
}

#[derive(Deserialize)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

impl Validate for LoginInput {
    fn validate(&mut self) -> Result<(), AppError> {
        self.email = normalize_email(&self.email);
        Ok(())
    }
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

#[derive(Serialize)]
pub struct Session {
    pub token: String,
    pub user: User,
}
