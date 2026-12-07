use crate::auth::models::User;
use crate::infra::models::{PREFIX_MEMBER, PREFIX_USER, PREFIX_WORKSPACE, new_id};
use crate::infra::schemas::AppError;
use crate::scopes::enums::Scope;
use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode, get_current_timestamp,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use std::num::NonZero;
use std::sync::LazyLock;
use std::thread::available_parallelism;
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;

const TOKEN_TTL_SECONDS: u64 = 30 * 24 * 60 * 60;

static HASHING: LazyLock<Semaphore> =
    LazyLock::new(|| Semaphore::new(available_parallelism().map_or(1, NonZero::get)));

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    iat: u64,
    exp: u64,
}

pub fn issue_token(secret: &str, user_id: &str) -> Result<String, AppError> {
    let now = get_current_timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        iat: now,
        exp: now + TOKEN_TTL_SECONDS,
    };
    EncodingKey::from_secret(secret.as_bytes())
        .and_then(|key| encode(&Header::new(Algorithm::HS256), &claims, &key))
        .map_err(|error| AppError::Internal(error.to_string()))
}

pub fn token_subject(secret: &str, token: &str) -> Option<String> {
    DecodingKey::from_secret(secret.as_bytes())
        .and_then(|key| decode::<Claims>(token, &key, &Validation::new(Algorithm::HS256)))
        .ok()
        .map(|data| data.claims.sub)
}

async fn hashing<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, AppError> {
    let permit = HASHING
        .acquire()
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?;
    spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))
}

pub async fn hash_password(password: String) -> Result<String, AppError> {
    hashing(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash: PasswordHash| hash.to_string())
    })
    .await?
    .map_err(|error| AppError::Internal(error.to_string()))
}

async fn password_matches(password: String, hash: String) -> Result<bool, AppError> {
    hashing(move || {
        PasswordHash::new(&hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        })
    })
    .await
}

pub async fn create_user(
    tx: &mut PgConnection,
    name: &str,
    email: &str,
    password_hash: &str,
) -> Result<User, AppError> {
    let user = User {
        id: new_id(PREFIX_USER),
        email: email.to_string(),
        name: name.to_string(),
    };
    sqlx::query("INSERT INTO users (id, name, email, password_hash) VALUES ($1, $2, $3, $4)")
        .bind(&user.id)
        .bind(&user.name)
        .bind(&user.email)
        .bind(password_hash)
        .execute(&mut *tx)
        .await
        .map_err(AppError::on_unique("email already registered"))?;

    for scope in Scope::ALL {
        let workspace_id = new_id(PREFIX_WORKSPACE);
        sqlx::query("INSERT INTO workspaces (id, scope, owner_id) VALUES ($1, $2, $3)")
            .bind(&workspace_id)
            .bind(scope.as_str())
            .bind(&user.id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO memberships (user_id, scope, workspace_id) VALUES ($1, $2, $3)")
            .bind(&user.id)
            .bind(scope.as_str())
            .bind(&workspace_id)
            .execute(&mut *tx)
            .await?;
        if scope == Scope::Household {
            sqlx::query(
                "INSERT INTO members (id, workspace_id, user_id, name) VALUES ($1, $2, $3, $4)",
            )
            .bind(new_id(PREFIX_MEMBER))
            .bind(&workspace_id)
            .bind(&user.id)
            .bind(&user.name)
            .execute(&mut *tx)
            .await?;
        }
    }
    Ok(user)
}

pub async fn authenticate(db: &PgPool, email: &str, password: String) -> Result<User, AppError> {
    let rejected = || AppError::Unauthorized("wrong email or password".to_string());
    let found: Option<(String, String, String)> =
        sqlx::query_as("SELECT id, name, password_hash FROM users WHERE email = $1")
            .bind(email)
            .fetch_optional(db)
            .await?;
    let Some((id, name, hash)) = found else {
        hash_password(password).await?;
        return Err(rejected());
    };
    if !password_matches(password, hash).await? {
        return Err(rejected());
    }
    Ok(User {
        id,
        email: email.to_string(),
        name,
    })
}
