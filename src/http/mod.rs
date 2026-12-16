pub mod calendar;
pub mod health;

use std::sync::Arc;

use axum::Router;
use axum::routing::get;

use crate::services::calendar::CalendarService;

pub fn build_router(calendars: Arc<CalendarService>) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .route("/readiness", get(health::readiness))
        .route("/v1/today", get(calendar::get_today))
        .route("/v1/calendar", get(calendar::get_calendar))
        .route("/v1/calendar/{date}", get(calendar::get_calendar_day))
        .with_state(calendars)
}
