pub mod config;
pub mod domain;
pub mod http;
pub mod providers;
pub mod repositories;
pub mod scheduler;
pub mod services;

use std::sync::Arc;

use thiserror::Error;

use crate::config::AppConfig;
use crate::providers::ProviderError;
use crate::providers::colombian_ordo::client::{ColombianOrdoClient, OrdoClientConfig};
use crate::repositories::RepositoryError;
use crate::repositories::filesystem::FilesystemCalendarCacheRepository;
use crate::services::calendar::CalendarService;
use crate::services::refresh::RefreshService;

#[derive(Debug, Error)]
pub enum BootstrapError {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    Provider(#[from] ProviderError),
}

pub struct Services {
    pub calendars: Arc<CalendarService>,
    pub refresh: Arc<RefreshService>,
}

/// Wires up the filesystem cache repository, CEC HTTP provider, and core services.
///
/// # Errors
/// Returns [`BootstrapError`] if the cached calendar cannot be loaded or the HTTP client fails to build.
pub async fn create_services(config: &AppConfig) -> Result<Services, BootstrapError> {
    let repository = Arc::new(FilesystemCalendarCacheRepository::new(&config.data_dir));
    let calendars = Arc::new(CalendarService::new(repository));
    calendars.initialize().await?;

    let provider = Arc::new(ColombianOrdoClient::new(OrdoClientConfig {
        url: config.ordo_api_url.clone(),
        api_key: config.ordo_api_key.clone(),
        api_token: config.ordo_api_token.clone(),
        api_name: config.ordo_api_name.clone(),
        timeout_ms: config.ordo_timeout_ms,
    })?);
    let refresh = Arc::new(RefreshService::new(provider, Arc::clone(&calendars)));

    Ok(Services { calendars, refresh })
}
