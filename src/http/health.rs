use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::domain::calendar::{CalendarDate, FetchedAt};
use crate::services::calendar::CalendarService;

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

#[derive(Serialize)]
struct NotReadyResponse {
    status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadinessCalendar {
    valid_from: CalendarDate,
    valid_through: CalendarDate,
    fetched_at: FetchedAt,
}

#[derive(Serialize)]
struct ReadyResponse {
    status: &'static str,
    calendar: ReadinessCalendar,
}

pub(super) async fn health() -> impl IntoResponse {
    Json(HealthResponse { status: "ok" })
}

pub(super) async fn readiness(State(calendars): State<Arc<CalendarService>>) -> Response {
    let Some(calendar) = calendars.get_stored() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(NotReadyResponse {
                status: "not-ready",
            }),
        )
            .into_response();
    };

    Json(ReadyResponse {
        status: "ready",
        calendar: ReadinessCalendar {
            valid_from: calendar.valid_from,
            valid_through: calendar.valid_through,
            fetched_at: calendar.fetched_at.clone(),
        },
    })
    .into_response()
}
