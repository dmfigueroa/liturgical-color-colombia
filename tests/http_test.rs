use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::DateTime;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use liturgical_color_colombia::domain::calendar::{
    CalendarDate, Celebration, DayColors, Evening, EveningReason, FetchedAt, LiturgicalColor,
    LiturgicalDay, StoredLiturgicalCalendar,
};
use liturgical_color_colombia::http::build_router;
use liturgical_color_colombia::providers::BoxFuture;
use liturgical_color_colombia::repositories::{CalendarCacheRepository, RepositoryError};
use liturgical_color_colombia::services::calendar::CalendarService;

struct InMemoryRepository {
    stored: Option<StoredLiturgicalCalendar>,
}

impl CalendarCacheRepository for InMemoryRepository {
    fn load(&self) -> BoxFuture<'_, Result<Option<StoredLiturgicalCalendar>, RepositoryError>> {
        let stored = self.stored.clone();
        Box::pin(async move { Ok(stored) })
    }

    fn save(
        &self,
        _calendar: StoredLiturgicalCalendar,
    ) -> BoxFuture<'_, Result<(), RepositoryError>> {
        Box::pin(async { Ok(()) })
    }
}

#[expect(clippy::unwrap_used, reason = "test fixture helper")]
fn fixture_calendar(fetched_at: &str) -> StoredLiturgicalCalendar {
    StoredLiturgicalCalendar::new(
        FetchedAt::parse(fetched_at).unwrap(),
        CalendarDate::parse("2026-08-22").unwrap(),
        CalendarDate::parse("2026-08-23").unwrap(),
        vec![
            LiturgicalDay {
                date: CalendarDate::parse("2026-08-22").unwrap(),
                season: Some("II TIEMPO ORDINARIO".to_owned()),
                celebration: Celebration {
                    rank: Some("Memoria obligatoria".to_owned()),
                    names: vec!["Bienaventurada Virgen María".to_owned()],
                },
                colors: DayColors {
                    primary: LiturgicalColor::White,
                    alternatives: vec![],
                    source_label: "Blanco".to_owned(),
                },
                evening: Evening {
                    transitions_to_next_day: true,
                    reason: Some(EveningReason::FirstVespers),
                },
            },
            LiturgicalDay {
                date: CalendarDate::parse("2026-08-23").unwrap(),
                season: Some("II TIEMPO ORDINARIO".to_owned()),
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
            },
        ],
    )
    .unwrap()
}

#[expect(clippy::unwrap_used, reason = "test setup helper")]
async fn make_service(
    stored: Option<StoredLiturgicalCalendar>,
    now_iso: &str,
) -> Arc<CalendarService> {
    let now = DateTime::parse_from_rfc3339(now_iso).unwrap().to_utc();
    let repo = Arc::new(InMemoryRepository { stored });
    let service = Arc::new(CalendarService::with_clock(repo, Arc::new(move || now)));
    service.initialize().await.unwrap();
    service
}

#[expect(clippy::unwrap_used, reason = "test HTTP helper")]
async fn send(
    router: axum::Router,
    uri: &str,
    if_none_match: Option<&str>,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut builder = Request::builder().uri(uri);
    if let Some(etag) = if_none_match {
        builder = builder.header("if-none-match", etag);
    }
    let response = router
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, headers, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn reports_liveness_and_cached_readiness() {
    let service = make_service(
        Some(fixture_calendar("2026-08-22T13:00:00.000Z")),
        "2026-08-22T14:00:00Z",
    )
    .await;

    let (status, _, body) = send(build_router(Arc::clone(&service)), "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        serde_json::json!({ "status": "ok" })
    );

    let (status, _, body) = send(build_router(service), "/readiness", None).await;
    assert_eq!(status, StatusCode::OK);
    let ready: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(ready["status"], "ready");
    assert_eq!(ready["calendar"]["validFrom"], "2026-08-22");
    assert_eq!(ready["calendar"]["validThrough"], "2026-08-23");
    assert_eq!(ready["calendar"]["fetchedAt"], "2026-08-22T13:00:00.000Z");
}

#[tokio::test]
async fn serves_normalized_calendar_and_honors_if_none_match() {
    let service = make_service(
        Some(fixture_calendar("2026-08-22T13:00:00.000Z")),
        "2026-08-22T14:00:00Z",
    )
    .await;

    let (status, headers, body) =
        send(build_router(Arc::clone(&service)), "/v1/calendar", None).await;
    assert_eq!(status, StatusCode::OK);
    let parsed: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["days"].as_array().unwrap().len(), 2);
    assert_eq!(parsed["stale"], false);
    assert!(
        headers["cache-control"]
            .to_str()
            .unwrap()
            .contains("stale-if-error=604800")
    );

    let etag = headers["etag"].to_str().unwrap().to_owned();
    let (status, _, body) = send(build_router(service), "/v1/calendar", Some(&etag)).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(body.is_empty());
}

#[tokio::test]
async fn calendar_etag_excludes_fetched_at_and_stale_metadata() {
    let fresh_service = make_service(
        Some(fixture_calendar("2026-08-22T13:00:00.000Z")),
        "2026-08-22T14:00:00Z",
    )
    .await;
    let stale_service = make_service(
        Some(fixture_calendar("2026-08-18T10:00:00.000Z")),
        "2026-08-22T14:00:00Z",
    )
    .await;

    let (_, fresh_headers, _) = send(build_router(fresh_service), "/v1/calendar", None).await;
    let (_, stale_headers, stale_body) =
        send(build_router(stale_service), "/v1/calendar", None).await;

    assert_eq!(fresh_headers["etag"], stale_headers["etag"]);
    let stale_json: Value = serde_json::from_str(&stale_body).unwrap();
    assert_eq!(stale_json["stale"], true);
}

#[tokio::test]
async fn serves_a_day_and_distinguishes_invalid_and_absent_dates() {
    let service = make_service(
        Some(fixture_calendar("2026-08-22T13:00:00.000Z")),
        "2026-08-22T14:00:00Z",
    )
    .await;

    let (status, headers, body) = send(
        build_router(Arc::clone(&service)),
        "/v1/calendar/2026-08-22",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let parsed: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["colors"]["primary"], "white");

    let etag = headers["etag"].to_str().unwrap();
    let (status, _, body) = send(
        build_router(Arc::clone(&service)),
        "/v1/calendar/2026-08-22",
        Some(etag),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(body.is_empty());

    let (status, _, body) = send(
        build_router(Arc::clone(&service)),
        "/v1/calendar/2026-02-30",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        serde_json::json!({ "error": "invalid_date" })
    );

    let (status, _, body) = send(build_router(service), "/v1/calendar/2026-08-24", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        serde_json::json!({ "error": "date_not_cached" })
    );
}

#[tokio::test]
async fn serves_today_and_tomorrow_with_conditional_caching() {
    let service = make_service(
        Some(fixture_calendar("2026-08-22T13:00:00.000Z")),
        "2026-08-22T14:00:00Z",
    )
    .await;

    let (status, headers, body) = send(build_router(Arc::clone(&service)), "/v1/today", None).await;
    assert_eq!(status, StatusCode::OK);
    let parsed: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["date"], "2026-08-22");
    assert_eq!(parsed["today"]["date"], "2026-08-22");
    assert_eq!(parsed["today"]["colors"]["primary"], "white");
    assert_eq!(parsed["tomorrow"]["date"], "2026-08-23");
    assert_eq!(parsed["tomorrow"]["colors"]["primary"], "green");

    let etag = headers["etag"].to_str().unwrap();
    let (status, _, body) = send(build_router(service), "/v1/today", Some(etag)).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(body.is_empty());
}

#[tokio::test]
async fn returns_unavailable_when_there_is_no_cache() {
    let service = make_service(None, "2026-08-22T14:00:00Z").await;

    let (status, _, _) = send(build_router(Arc::clone(&service)), "/readiness", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

    let (status, _, _) = send(build_router(Arc::clone(&service)), "/v1/today", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

    let (status, _, _) = send(build_router(service), "/v1/calendar", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}
