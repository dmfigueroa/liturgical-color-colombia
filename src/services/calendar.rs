use std::sync::{Arc, RwLock};

use chrono::{DateTime, Duration, Utc};
use chrono_tz::America::Bogota;

use crate::domain::calendar::{CalendarDate, LiturgicalDay, StoredLiturgicalCalendar};
use crate::repositories::{CalendarCacheRepository, RepositoryError};

pub type Clock = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;

pub struct CalendarService {
    calendar: RwLock<Option<Arc<StoredLiturgicalCalendar>>>,
    repository: Arc<dyn CalendarCacheRepository>,
    clock: Clock,
}

impl CalendarService {
    #[must_use]
    pub fn new(repository: Arc<dyn CalendarCacheRepository>) -> Self {
        Self::with_clock(repository, Arc::new(Utc::now))
    }

    #[must_use]
    pub fn with_clock(repository: Arc<dyn CalendarCacheRepository>, clock: Clock) -> Self {
        Self {
            calendar: RwLock::new(None),
            repository,
            clock,
        }
    }

    /// Loads any existing calendar from the cache repository into memory.
    ///
    /// # Errors
    /// Returns [`RepositoryError`] if the cache exists on disk but cannot be read or parsed.
    pub async fn initialize(&self) -> Result<(), RepositoryError> {
        let loaded = self.repository.load().await?;
        let mut guard = self
            .calendar
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = loaded.map(Arc::new);
        Ok(())
    }

    #[must_use]
    pub fn has_calendar(&self) -> bool {
        self.calendar
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    #[must_use]
    pub fn get_stored(&self) -> Option<Arc<StoredLiturgicalCalendar>> {
        self.calendar
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    #[must_use]
    pub fn get_day(&self, date: CalendarDate) -> Option<LiturgicalDay> {
        let stored = self.get_stored()?;
        stored.days.iter().find(|day| day.date == date).cloned()
    }

    #[must_use]
    pub fn get_current_date(&self) -> CalendarDate {
        let bogota_now = (self.clock)().with_timezone(&Bogota);
        CalendarDate::from_naive_date(bogota_now.date_naive())
    }

    #[must_use]
    pub fn needs_refresh(&self) -> bool {
        match self.age() {
            None => true,
            Some(age) => age > Duration::hours(24),
        }
    }

    #[must_use]
    pub fn is_stale(&self) -> bool {
        self.age().is_some_and(|age| age > Duration::hours(48))
    }

    /// Persists the calendar and atomically swaps the in-memory cache on success.
    ///
    /// # Errors
    /// Returns [`RepositoryError`] if persistence fails; the existing in-memory cache is kept.
    pub async fn replace(&self, calendar: StoredLiturgicalCalendar) -> Result<(), RepositoryError> {
        self.repository.save(calendar.clone()).await?;
        let mut guard = self
            .calendar
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = Some(Arc::new(calendar));
        Ok(())
    }

    fn age(&self) -> Option<Duration> {
        let stored = self.get_stored()?;
        Some((self.clock)().signed_duration_since(stored.fetched_at.instant()))
    }
}
