use crate::auth::models::User;
use crate::infra::schemas::{AppError, Validate, clean_name};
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
        clean_name(&mut self.name)?;
        self.email = normalize_email(&self.email);
        check_no_nul(&self.email)?;
        let invalid = |detail: &str| Err(AppError::BadRequest(detail.to_string()));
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
        check_no_nul(&self.email)
    }
}

fn check_no_nul(email: &str) -> Result<(), AppError> {
    if email.contains('\0') {
        return Err(AppError::BadRequest("email is not valid".to_string()));
    }
    Ok(())
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

#[derive(Serialize)]
pub struct Session {
    pub token: String,
    pub user: User,
}
