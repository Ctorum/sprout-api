use axum::http::HeaderValue;
use std::env;

const MIN_SECRET_LEN: usize = 32;

pub struct Settings {
    pub database_url: String,
    pub jwt_secret: String,
    pub port: u16,
    pub cors_origins: Vec<HeaderValue>,
    pub seed_demo: bool,
}

impl Settings {
    pub fn from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();
        let var = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());

        let database_url = var("DATABASE_URL").ok_or("DATABASE_URL is required")?;
        let jwt_secret = var("JWT_SECRET").unwrap_or_default();
        if jwt_secret.len() < MIN_SECRET_LEN {
            return Err(format!(
                "JWT_SECRET needs at least {MIN_SECRET_LEN} characters (openssl rand -hex 32)"
            ));
        }
        let port = match var("PORT") {
            Some(port) => port.parse().map_err(|_| "PORT must be a port number")?,
            None => 8080,
        };
        let cors_origins = var("CORS_ORIGIN")
            .unwrap_or_else(|| "http://localhost:3000".to_string())
            .split(',')
            .map(|origin| {
                HeaderValue::from_str(origin.trim())
                    .map_err(|_| format!("invalid CORS_ORIGIN: {origin}"))
            })
            .collect::<Result<_, _>>()?;

        Ok(Self {
            database_url,
            jwt_secret,
            port,
            cors_origins,
            seed_demo: var("SEED_DEMO").as_deref() == Some("true"),
        })
    }
}
