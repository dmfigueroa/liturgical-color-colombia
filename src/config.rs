use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

use thiserror::Error;
use url::Url;

pub const DEFAULT_HOST: &str = "0.0.0.0";
pub const DEFAULT_PORT: u16 = 3000;
pub const DEFAULT_DATA_DIR: &str = "/data";
pub const DEFAULT_LOG_LEVEL: &str = "info";
pub const DEFAULT_ORDO_API_URL: &str = "https://74j2tngwfd.execute-api.us-east-1.amazonaws.com/api-app/ediciones/obtener-contenido-principal";
pub const DEFAULT_ORDO_API_NAME: &str = "APP-ORDO";
pub const DEFAULT_ORDO_TIMEOUT_MS: u64 = 15_000;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing or empty required environment variable: {0}")]
    MissingRequired(&'static str),
    #[error("invalid value for {name}: {reason}")]
    InvalidValue { name: &'static str, reason: String },
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub log_level: String,
    pub ordo_api_url: Url,
    pub ordo_api_key: String,
    pub ordo_api_token: String,
    pub ordo_api_name: String,
    pub ordo_timeout_ms: u64,
}

impl AppConfig {
    /// Loads configuration from process environment, after optionally importing `.env`.
    ///
    /// # Errors
    /// Returns [`ConfigError`] when required variables are missing or invalid.
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();
        let vars: HashMap<String, String> = env::vars().collect();
        Self::from_map(&vars)
    }

    /// Loads configuration from an explicit map of environment variables.
    ///
    /// # Errors
    /// Returns [`ConfigError`] when required variables are missing or invalid.
    pub fn from_map(vars: &HashMap<String, String>) -> Result<Self, ConfigError> {
        let host = vars
            .get("HOST")
            .cloned()
            .unwrap_or_else(|| DEFAULT_HOST.to_owned());

        let port = match vars.get("PORT") {
            Some(raw) => {
                let parsed: u16 = raw.parse().map_err(|_| ConfigError::InvalidValue {
                    name: "PORT",
                    reason: format!("expected integer in 1..=65535, got {raw:?}"),
                })?;
                if parsed == 0 {
                    return Err(ConfigError::InvalidValue {
                        name: "PORT",
                        reason: "must be >= 1".to_owned(),
                    });
                }
                parsed
            }
            None => DEFAULT_PORT,
        };

        let data_dir = PathBuf::from(
            vars.get("DATA_DIR")
                .map_or(DEFAULT_DATA_DIR, String::as_str),
        );

        let log_level = vars
            .get("LOG_LEVEL")
            .cloned()
            .unwrap_or_else(|| DEFAULT_LOG_LEVEL.to_owned());

        let raw_url = vars
            .get("ORDO_API_URL")
            .map_or(DEFAULT_ORDO_API_URL, String::as_str);
        let ordo_api_url = Url::parse(raw_url).map_err(|err| ConfigError::InvalidValue {
            name: "ORDO_API_URL",
            reason: err.to_string(),
        })?;

        let ordo_api_key = vars
            .get("ORDO_API_KEY")
            .filter(|v| !v.is_empty())
            .cloned()
            .ok_or(ConfigError::MissingRequired("ORDO_API_KEY"))?;

        let ordo_api_token = vars
            .get("ORDO_API_TOKEN")
            .filter(|v| !v.is_empty())
            .cloned()
            .ok_or(ConfigError::MissingRequired("ORDO_API_TOKEN"))?;

        let ordo_api_name = vars
            .get("ORDO_API_NAME")
            .cloned()
            .unwrap_or_else(|| DEFAULT_ORDO_API_NAME.to_owned());

        let ordo_timeout_ms = match vars.get("ORDO_TIMEOUT_MS") {
            Some(raw) => {
                let parsed: u64 = raw.parse().map_err(|_| ConfigError::InvalidValue {
                    name: "ORDO_TIMEOUT_MS",
                    reason: format!("expected positive integer, got {raw:?}"),
                })?;
                if parsed == 0 {
                    return Err(ConfigError::InvalidValue {
                        name: "ORDO_TIMEOUT_MS",
                        reason: "must be > 0".to_owned(),
                    });
                }
                parsed
            }
            None => DEFAULT_ORDO_TIMEOUT_MS,
        };

        Ok(Self {
            host,
            port,
            data_dir,
            log_level,
            ordo_api_url,
            ordo_api_key,
            ordo_api_token,
            ordo_api_name,
            ordo_timeout_ms,
        })
    }
}
