use std::time::Duration;

use chrono::Utc;
use reqwest::Client;
use url::Url;

use crate::domain::calendar::{FetchedAt, StoredLiturgicalCalendar};
use crate::providers::{BoxFuture, CalendarProvider, ProviderError};

use super::normalizer::normalize_cec_calendar;
use super::schema::CecResponseDto;

#[derive(Debug, Clone)]
pub struct OrdoClientConfig {
    pub url: Url,
    pub api_key: String,
    pub api_token: String,
    pub api_name: String,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone)]
pub struct ColombianOrdoClient {
    config: OrdoClientConfig,
    http: Client,
}

impl ColombianOrdoClient {
    /// Creates an HTTP client configured with the upstream timeout.
    ///
    /// # Errors
    /// Returns [`ProviderError`] if the underlying HTTP client fails to initialize.
    pub fn new(config: OrdoClientConfig) -> Result<Self, ProviderError> {
        let http = Client::builder()
            .timeout(Duration::from_millis(config.timeout_ms))
            .build()
            .map_err(|_| ProviderError::new("ClientInitError"))?;
        Ok(Self { config, http })
    }

    async fn fetch_inner(&self) -> Result<StoredLiturgicalCalendar, ProviderError> {
        let response = self
            .http
            .get(self.config.url.clone())
            .header("Content-Type", "application/json")
            .header("API-KEY", &self.config.api_key)
            .header("API-TOKEN", &self.config.api_token)
            .header("API-NAME", &self.config.api_name)
            .send()
            .await
            .map_err(|err| {
                if err.is_timeout() {
                    ProviderError::new("TimeoutError")
                } else {
                    ProviderError::new("NetworkError")
                }
            })?;

        if !response.status().is_success() {
            return Err(ProviderError::new("HttpError"));
        }

        let body = response
            .text()
            .await
            .map_err(|_| ProviderError::new("BodyReadError"))?;

        let dto: CecResponseDto =
            serde_json::from_str(&body).map_err(|_| ProviderError::new("ValidationError"))?;

        normalize_cec_calendar(&dto, FetchedAt::from_utc(Utc::now()))
            .map_err(|_| ProviderError::new("NormalizationError"))
    }
}

impl CalendarProvider for ColombianOrdoClient {
    fn fetch_calendar(&self) -> BoxFuture<'_, Result<StoredLiturgicalCalendar, ProviderError>> {
        Box::pin(self.fetch_inner())
    }
}
