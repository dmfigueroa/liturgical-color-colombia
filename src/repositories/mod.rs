pub mod filesystem;

use thiserror::Error;

use crate::domain::calendar::StoredLiturgicalCalendar;
use crate::providers::BoxFuture;

#[derive(Debug, Error)]
pub enum RepositoryError {
    #[error("cache I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("cache serialization failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("cache background task failed: {0}")]
    Join(#[from] tokio::task::JoinError),
}

pub trait CalendarCacheRepository: Send + Sync {
    fn load(&self) -> BoxFuture<'_, Result<Option<StoredLiturgicalCalendar>, RepositoryError>>;
    fn save(
        &self,
        calendar: StoredLiturgicalCalendar,
    ) -> BoxFuture<'_, Result<(), RepositoryError>>;
}
