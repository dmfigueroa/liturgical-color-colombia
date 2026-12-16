use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use liturgical_color_colombia::domain::calendar::{
    CalendarDate, Celebration, DayColors, Evening, FetchedAt, LiturgicalColor, LiturgicalDay,
    StoredLiturgicalCalendar,
};
use liturgical_color_colombia::providers::{BoxFuture, CalendarProvider, ProviderError};
use liturgical_color_colombia::repositories::CalendarCacheRepository;
use liturgical_color_colombia::repositories::filesystem::FilesystemCalendarCacheRepository;
use liturgical_color_colombia::services::calendar::CalendarService;
use liturgical_color_colombia::services::refresh::RefreshService;

#[expect(clippy::unwrap_used, reason = "test fixture helper")]
fn sample_calendar() -> StoredLiturgicalCalendar {
    StoredLiturgicalCalendar::new(
        FetchedAt::parse("2026-08-22T13:00:00.000Z").unwrap(),
        CalendarDate::parse("2026-08-19").unwrap(),
        CalendarDate::parse("2026-08-22").unwrap(),
        vec![LiturgicalDay {
            date: CalendarDate::parse("2026-08-19").unwrap(),
            season: None,
            celebration: Celebration {
                rank: None,
                names: vec![],
            },
            colors: DayColors {
                primary: LiturgicalColor::Green,
                alternatives: vec![],
                source_label: "Verde".to_owned(),
            },
            evening: Evening {
                transitions_to_next_day: false,
                reason: None,
            },
        }],
    )
    .unwrap()
}

struct FailingProvider;

impl CalendarProvider for FailingProvider {
    fn fetch_calendar(&self) -> BoxFuture<'_, Result<StoredLiturgicalCalendar, ProviderError>> {
        Box::pin(async { Err(ProviderError::new("SimulatedError")) })
    }
}

struct CountingProvider {
    calendar: StoredLiturgicalCalendar,
    calls: Arc<AtomicUsize>,
    delay: Duration,
}

impl CalendarProvider for CountingProvider {
    fn fetch_calendar(&self) -> BoxFuture<'_, Result<StoredLiturgicalCalendar, ProviderError>> {
        let calendar = self.calendar.clone();
        let calls = Arc::clone(&self.calls);
        let delay = self.delay;
        Box::pin(async move {
            calls.fetch_add(1, Ordering::SeqCst);
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            Ok(calendar)
        })
    }
}

#[tokio::test]
async fn loads_calendar_after_process_restart() {
    let dir = tempfile::tempdir().unwrap();
    let calendar = sample_calendar();

    FilesystemCalendarCacheRepository::new(dir.path())
        .save(calendar.clone())
        .await
        .unwrap();

    let reloaded = FilesystemCalendarCacheRepository::new(dir.path())
        .load()
        .await
        .unwrap();

    assert_eq!(reloaded, Some(calendar));
}

#[tokio::test]
async fn does_not_replace_existing_calendar_after_provider_failure() {
    let dir = tempfile::tempdir().unwrap();
    let calendar = sample_calendar();
    let repository = Arc::new(FilesystemCalendarCacheRepository::new(dir.path()));
    repository.save(calendar.clone()).await.unwrap();

    let service = Arc::new(CalendarService::new(repository.clone()));
    service.initialize().await.unwrap();

    let refresh = RefreshService::new(Arc::new(FailingProvider), Arc::clone(&service));

    assert!(!refresh.refresh().await);
    assert_eq!(repository.load().await.unwrap(), Some(calendar));
}

#[tokio::test]
async fn atomically_replaces_calendar_after_successful_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let calendar = sample_calendar();
    let repository = Arc::new(FilesystemCalendarCacheRepository::new(dir.path()));
    let service = Arc::new(CalendarService::new(repository.clone()));
    service.initialize().await.unwrap();

    let calls = Arc::new(AtomicUsize::new(0));
    let provider = Arc::new(CountingProvider {
        calendar: calendar.clone(),
        calls,
        delay: Duration::ZERO,
    });
    let refresh = RefreshService::new(provider, Arc::clone(&service));

    assert!(refresh.refresh().await);
    assert_eq!(repository.load().await.unwrap(), Some(calendar));
}

#[tokio::test]
async fn coalesces_concurrent_refresh_calls() {
    let dir = tempfile::tempdir().unwrap();
    let calendar = sample_calendar();
    let repository = Arc::new(FilesystemCalendarCacheRepository::new(dir.path()));
    let service = Arc::new(CalendarService::new(repository));
    service.initialize().await.unwrap();

    let calls = Arc::new(AtomicUsize::new(0));
    let provider = Arc::new(CountingProvider {
        calendar,
        calls: Arc::clone(&calls),
        delay: Duration::from_millis(40),
    });
    let refresh = Arc::new(RefreshService::new(provider, Arc::clone(&service)));

    let (first, second, third) =
        tokio::join!(refresh.refresh(), refresh.refresh(), refresh.refresh());
    assert!(first);
    assert!(second);
    assert!(third);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
