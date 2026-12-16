use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};

use liturgical_color_colombia::config::AppConfig;
use liturgical_color_colombia::domain::calendar::{
    CalendarDate, Celebration, DayColors, Evening, FetchedAt, LiturgicalColor, LiturgicalDay,
    StoredLiturgicalCalendar,
};
use liturgical_color_colombia::providers::{BoxFuture, CalendarProvider, ProviderError};
use liturgical_color_colombia::repositories::filesystem::FilesystemCalendarCacheRepository;
use liturgical_color_colombia::scheduler::CalendarRefreshScheduler;
use liturgical_color_colombia::services::calendar::CalendarService;
use liturgical_color_colombia::services::refresh::RefreshService;

#[test]
fn loads_config_defaults_and_rejects_missing_credentials() {
    let empty = HashMap::new();
    assert!(AppConfig::from_map(&empty).is_err());

    let mut valid = HashMap::new();
    valid.insert("ORDO_API_KEY".to_owned(), "key".to_owned());
    valid.insert("ORDO_API_TOKEN".to_owned(), "token".to_owned());
    let cfg = AppConfig::from_map(&valid).unwrap();
    assert_eq!(cfg.host, "0.0.0.0");
    assert_eq!(cfg.port, 3000);
    assert_eq!(cfg.data_dir.to_str().unwrap(), "/data");
    assert_eq!(cfg.log_level, "info");
    assert_eq!(cfg.ordo_api_name, "APP-ORDO");
    assert_eq!(cfg.ordo_timeout_ms, 15_000);

    valid.insert("PORT".to_owned(), "0".to_owned());
    assert!(AppConfig::from_map(&valid).is_err());
}

struct StubProvider {
    calls: Arc<AtomicUsize>,
}

impl CalendarProvider for StubProvider {
    #[expect(clippy::unwrap_used, reason = "test stub fixture")]
    fn fetch_calendar(&self) -> BoxFuture<'_, Result<StoredLiturgicalCalendar, ProviderError>> {
        let calls = Arc::clone(&self.calls);
        Box::pin(async move {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(StoredLiturgicalCalendar::new(
                FetchedAt::parse("2026-08-22T08:00:00.000Z").unwrap(),
                CalendarDate::parse("2026-08-22").unwrap(),
                CalendarDate::parse("2026-08-22").unwrap(),
                vec![LiturgicalDay {
                    date: CalendarDate::parse("2026-08-22").unwrap(),
                    season: None,
                    celebration: Celebration {
                        rank: None,
                        names: vec![],
                    },
                    colors: DayColors {
                        primary: LiturgicalColor::White,
                        alternatives: vec![],
                        source_label: "Blanco".to_owned(),
                    },
                    evening: Evening {
                        transitions_to_next_day: false,
                        reason: None,
                    },
                }],
            )
            .unwrap())
        })
    }
}

#[tokio::test]
async fn scheduler_refreshes_once_per_bogota_date_at_03_00() {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(FilesystemCalendarCacheRepository::new(dir.path()));
    let service = Arc::new(CalendarService::new(repo));
    let calls = Arc::new(AtomicUsize::new(0));
    let refresh = Arc::new(RefreshService::new(
        Arc::new(StubProvider {
            calls: Arc::clone(&calls),
        }),
        service,
    ));

    let current_time = Arc::new(Mutex::new(
        DateTime::parse_from_rfc3339("2026-08-22T07:59:00Z")
            .unwrap()
            .to_utc(),
    ));
    let clock = {
        let current_time = Arc::clone(&current_time);
        Arc::new(move || -> DateTime<Utc> { *current_time.lock().unwrap() })
    };

    let mut scheduler = CalendarRefreshScheduler::with_clock(refresh, clock);

    assert!(!scheduler.tick().await);
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    *current_time.lock().unwrap() = DateTime::parse_from_rfc3339("2026-08-22T08:05:00Z")
        .unwrap()
        .to_utc();
    assert!(scheduler.tick().await);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    *current_time.lock().unwrap() = DateTime::parse_from_rfc3339("2026-08-22T08:20:00Z")
        .unwrap()
        .to_utc();
    assert!(!scheduler.tick().await);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    *current_time.lock().unwrap() = DateTime::parse_from_rfc3339("2026-08-23T08:10:00Z")
        .unwrap()
        .to_utc();
    assert!(scheduler.tick().await);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}
