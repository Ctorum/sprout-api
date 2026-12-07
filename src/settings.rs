use axum::http::HeaderValue;
use std::env;
use std::ops::RangeInclusive;

const MIN_SECRET_LEN: usize = 32;

pub struct Settings {
    pub database_url: String,
    pub jwt_secret: String,
    pub port: u16,
    pub cors_origins: Vec<HeaderValue>,
    pub seed_demo: bool,
    pub login_max_attempts: u32,
    pub login_window_seconds: u32,
    pub trusted_proxy_hops: u32,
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

        let number = |name, default, range| bounded(name, var(name), default, range);
        let login_max_attempts = number("LOGIN_MAX_ATTEMPTS", 5, 1..=1000)?;
        let login_window_seconds = number("LOGIN_WINDOW_SECONDS", 900, 1..=86400)?;
        let trusted_proxy_hops = number("TRUSTED_PROXY_HOPS", 0, 0..=10)?;

        Ok(Self {
            database_url,
            jwt_secret,
            port,
            cors_origins,
            seed_demo: var("SEED_DEMO").as_deref() == Some("true"),
            login_max_attempts,
            login_window_seconds,
            trusted_proxy_hops,
        })
    }
}

fn bounded(
    name: &str,
    value: Option<String>,
    default: u32,
    range: RangeInclusive<u32>,
) -> Result<u32, String> {
    let Some(value) = value else {
        return Ok(default);
    };
    value
        .parse()
        .ok()
        .filter(|number| range.contains(number))
        .ok_or_else(|| {
            format!(
                "{name} must be an integer from {} to {}",
                range.start(),
                range.end()
            )
        })
}

#[cfg(test)]
mod tests {
    use super::bounded;

    #[test]
    fn limits_default_when_unset_and_reject_anything_out_of_range() {
        let parse = |value: Option<&str>| bounded("X", value.map(String::from), 5, 1..=10);
        assert_eq!(parse(None), Ok(5));
        assert_eq!(parse(Some("10")), Ok(10));
        for bad in ["0", "11", "-1", "five", " 3"] {
            assert!(parse(Some(bad)).is_err(), "{bad}");
        }
    }
}
