use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_NONE_MATCH};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::domain::calendar::{CalendarDate, LiturgicalDay};
use crate::services::calendar::CalendarService;

const CACHE_CONTROL_VALUE: &str = "public, max-age=3600, stale-if-error=604800";

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

#[derive(Serialize)]
struct TodayResponse {
    date: CalendarDate,
    today: LiturgicalDay,
    tomorrow: LiturgicalDay,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CalendarContentIdentity<'a> {
    calendar: &'a str,
    timezone: &'a str,
    valid_from: CalendarDate,
    valid_through: CalendarDate,
    days: &'a [LiturgicalDay],
}

fn etag_from_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let encoded = URL_SAFE_NO_PAD.encode(digest);
    format!("\"{encoded}\"")
}

fn matches_if_none_match(headers: &HeaderMap, tag: &str) -> bool {
    headers
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|header| header.split(','))
        .any(|part| part.trim() == tag)
}

fn cache_headers(tag: &str) -> HeaderMap {
    let mut headers = HeaderMap::with_capacity(3);
    if let Ok(etag_val) = HeaderValue::from_str(tag) {
        headers.insert(ETAG, etag_val);
    }
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(CACHE_CONTROL_VALUE));
    headers
}

fn json_error(status: StatusCode, code: &'static str) -> Response {
    (status, Json(ErrorBody { error: code })).into_response()
}

fn conditional_json_response(
    request_headers: &HeaderMap,
    tag: &str,
    body_bytes: Vec<u8>,
) -> Response {
    let mut headers = cache_headers(tag);
    if matches_if_none_match(request_headers, tag) {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    (StatusCode::OK, headers, body_bytes).into_response()
}

pub(super) async fn get_today(
    State(calendars): State<Arc<CalendarService>>,
    request_headers: HeaderMap,
) -> Response {
    if !calendars.has_calendar() {
        return json_error(StatusCode::SERVICE_UNAVAILABLE, "calendar_unavailable");
    }

    let date = calendars.get_current_date();
    let Some(next) = date.next_day() else {
        return json_error(StatusCode::NOT_FOUND, "date_not_cached");
    };

    let (Some(today), Some(tomorrow)) = (calendars.get_day(date), calendars.get_day(next)) else {
        return json_error(StatusCode::NOT_FOUND, "date_not_cached");
    };

    let response = TodayResponse {
        date,
        today,
        tomorrow,
    };
    let Ok(body) = serde_json::to_vec(&response) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let tag = etag_from_bytes(&body);
    conditional_json_response(&request_headers, &tag, body)
}

pub(super) async fn get_calendar(
    State(calendars): State<Arc<CalendarService>>,
    request_headers: HeaderMap,
) -> Response {
    let Some(stored) = calendars.get_stored() else {
        return json_error(StatusCode::SERVICE_UNAVAILABLE, "calendar_unavailable");
    };

    let identity = CalendarContentIdentity {
        calendar: &stored.calendar,
        timezone: &stored.timezone,
        valid_from: stored.valid_from,
        valid_through: stored.valid_through,
        days: &stored.days,
    };
    let Ok(identity_bytes) = serde_json::to_vec(&identity) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let tag = etag_from_bytes(&identity_bytes);

    if matches_if_none_match(&request_headers, &tag) {
        return (StatusCode::NOT_MODIFIED, cache_headers(&tag)).into_response();
    }

    let payload = stored.with_stale(calendars.is_stale());
    let Ok(body) = serde_json::to_vec(&payload) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    conditional_json_response(&request_headers, &tag, body)
}

pub(super) async fn get_calendar_day(
    State(calendars): State<Arc<CalendarService>>,
    Path(raw_date): Path<String>,
    request_headers: HeaderMap,
) -> Response {
    let Ok(date) = CalendarDate::parse(&raw_date) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid_date");
    };

    let Some(day) = calendars.get_day(date) else {
        return json_error(StatusCode::NOT_FOUND, "date_not_cached");
    };

    let Ok(body) = serde_json::to_vec(&day) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let tag = etag_from_bytes(&body);
    conditional_json_response(&request_headers, &tag, body)
}
