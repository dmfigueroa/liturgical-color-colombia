use std::sync::Arc;
use std::time::Duration;

use chrono::{Timelike, Utc};
use chrono_tz::America::Bogota;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{self, MissedTickBehavior};

use crate::domain::calendar::CalendarDate;
use crate::services::calendar::Clock;
use crate::services::refresh::RefreshService;

const POLL_INTERVAL: Duration = Duration::from_secs(15 * 60);
const REFRESH_HOUR_BOGOTA: u32 = 3;

pub struct CalendarRefreshScheduler {
    refresh: Arc<RefreshService>,
    clock: Clock,
    refreshed_on: Option<CalendarDate>,
}

impl CalendarRefreshScheduler {
    #[must_use]
    pub fn new(refresh: Arc<RefreshService>) -> Self {
        Self::with_clock(refresh, Arc::new(Utc::now))
    }

    #[must_use]
    pub fn with_clock(refresh: Arc<RefreshService>, clock: Clock) -> Self {
        Self {
            refresh,
            clock,
            refreshed_on: None,
        }
    }

    pub async fn tick(&mut self) -> bool {
        let bogota_now = (self.clock)().with_timezone(&Bogota);
        let today = CalendarDate::from_naive_date(bogota_now.date_naive());
        if bogota_now.hour() == REFRESH_HOUR_BOGOTA && self.refreshed_on != Some(today) {
            self.refreshed_on = Some(today);
            return self.refresh.refresh().await;
        }
        false
    }

    #[must_use]
    pub fn spawn(mut self, mut shutdown: watch::Receiver<bool>) -> JoinHandle<()> {
        tokio::spawn(async move {
            let mut interval = time::interval(POLL_INTERVAL);
            interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

            loop {
                tokio::select! {
                    biased;
                    _ = shutdown.changed() => {
                        if *shutdown.borrow() {
                            break;
                        }
                    }
                    _ = interval.tick() => {
                        self.tick().await;
                    }
                }
            }
        })
    }
}
