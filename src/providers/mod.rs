pub mod colombian_ordo;

use std::future::Future;
use std::pin::Pin;

use thiserror::Error;

use crate::domain::calendar::StoredLiturgicalCalendar;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Error)]
#[error("CEC calendar refresh failed ({reason})")]
pub struct ProviderError {
    pub reason: &'static str,
}

impl ProviderError {
    #[must_use]
    pub const fn new(reason: &'static str) -> Self {
        Self { reason }
    }
}

pub trait CalendarProvider: Send + Sync {
    fn fetch_calendar(&self) -> BoxFuture<'_, Result<StoredLiturgicalCalendar, ProviderError>>;
}
