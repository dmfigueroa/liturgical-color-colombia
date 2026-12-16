use std::sync::Arc;

use tokio::sync::{Mutex, watch};

use crate::providers::CalendarProvider;

use super::calendar::CalendarService;

pub struct RefreshService {
    in_flight: Mutex<Option<watch::Receiver<Option<bool>>>>,
    provider: Arc<dyn CalendarProvider>,
    calendars: Arc<CalendarService>,
}

impl RefreshService {
    #[must_use]
    pub fn new(provider: Arc<dyn CalendarProvider>, calendars: Arc<CalendarService>) -> Self {
        Self {
            in_flight: Mutex::new(None),
            provider,
            calendars,
        }
    }

    pub async fn refresh(&self) -> bool {
        let tx = {
            let mut guard = self.in_flight.lock().await;
            if let Some(mut rx) = guard.clone() {
                drop(guard);
                loop {
                    if let Some(outcome) = *rx.borrow_and_update() {
                        return outcome;
                    }
                    if rx.changed().await.is_err() {
                        return false;
                    }
                }
            }
            let (tx, rx) = watch::channel(None);
            *guard = Some(rx);
            tx
        };

        let outcome = self.run().await;

        {
            let mut guard = self.in_flight.lock().await;
            *guard = None;
        }
        let _ = tx.send(Some(outcome));

        outcome
    }

    async fn run(&self) -> bool {
        match self.provider.fetch_calendar().await {
            Ok(calendar) => {
                let valid_from = calendar.valid_from;
                let valid_through = calendar.valid_through;
                match self.calendars.replace(calendar).await {
                    Ok(()) => {
                        tracing::info!(
                            validFrom = %valid_from,
                            validThrough = %valid_through,
                            "calendar refreshed"
                        );
                        true
                    }
                    Err(err) => {
                        tracing::error!(
                            error = %err,
                            "calendar refresh failed; retaining existing cache"
                        );
                        false
                    }
                }
            }
            Err(err) => {
                tracing::error!(
                    error = %err,
                    "calendar refresh failed; retaining existing cache"
                );
                false
            }
        }
    }
}
