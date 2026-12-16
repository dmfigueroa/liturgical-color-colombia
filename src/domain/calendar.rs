use std::fmt;

use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use thiserror::Error;

pub const CALENDAR_ID: &str = "colombia-cec";
pub const TIMEZONE_ID: &str = "America/Bogota";

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid calendar identifier: expected {CALENDAR_ID}")]
    InvalidCalendarId,
    #[error("invalid timezone identifier: expected {TIMEZONE_ID}")]
    InvalidTimezone,
    #[error("invalid ISO date: {0}")]
    InvalidDate(String),
    #[error("invalid RFC 3339 timestamp: {0}")]
    InvalidTimestamp(String),
    #[error("calendar must contain at least one day")]
    EmptyDays,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate(NaiveDate);

impl CalendarDate {
    /// Parses a strict `YYYY-MM-DD` Gregorian date.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidDate`] if the syntax or calendar date is invalid.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        let bytes = value.as_bytes();
        let valid_shape = bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes[0..4].iter().all(u8::is_ascii_digit)
            && bytes[5..7].iter().all(u8::is_ascii_digit)
            && bytes[8..10].iter().all(u8::is_ascii_digit);

        if !valid_shape {
            return Err(DomainError::InvalidDate(value.to_owned()));
        }

        NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .map(Self)
            .map_err(|_| DomainError::InvalidDate(value.to_owned()))
    }

    #[must_use]
    pub const fn from_naive_date(date: NaiveDate) -> Self {
        Self(date)
    }

    #[must_use]
    pub fn next_day(self) -> Option<Self> {
        self.0.succ_opt().map(Self)
    }
}

impl fmt::Display for CalendarDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.format("%Y-%m-%d"))
    }
}

impl Serialize for CalendarDate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for CalendarDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedAt {
    raw: String,
    instant: DateTime<Utc>,
}

impl FetchedAt {
    /// Parses an RFC 3339 timestamp with explicit timezone offset.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTimestamp`] if parsing fails.
    pub fn parse(raw: impl Into<String>) -> Result<Self, DomainError> {
        let raw = raw.into();
        let parsed = DateTime::parse_from_rfc3339(&raw)
            .map_err(|_| DomainError::InvalidTimestamp(raw.clone()))?;
        Ok(Self {
            raw,
            instant: parsed.with_timezone(&Utc),
        })
    }

    #[must_use]
    pub fn from_utc(instant: DateTime<Utc>) -> Self {
        Self {
            raw: instant.to_rfc3339_opts(SecondsFormat::Millis, true),
            instant,
        }
    }

    #[must_use]
    pub const fn instant(&self) -> DateTime<Utc> {
        self.instant
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.raw
    }
}

impl Serialize for FetchedAt {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.raw)
    }
}

impl<'de> Deserialize<'de> for FetchedAt {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(raw).map_err(de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LiturgicalColor {
    Green,
    White,
    Red,
    Violet,
    Rose,
    Black,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EveningReason {
    #[serde(rename = "first-vespers")]
    FirstVespers,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Celebration {
    pub rank: Option<String>,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayColors {
    pub primary: LiturgicalColor,
    pub alternatives: Vec<LiturgicalColor>,
    pub source_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evening {
    pub transitions_to_next_day: bool,
    pub reason: Option<EveningReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiturgicalDay {
    pub date: CalendarDate,
    pub season: Option<String>,
    pub celebration: Celebration,
    pub colors: DayColors,
    pub evening: Evening,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawStoredLiturgicalCalendar", rename_all = "camelCase")]
pub struct StoredLiturgicalCalendar {
    pub calendar: String,
    pub timezone: String,
    pub fetched_at: FetchedAt,
    pub valid_from: CalendarDate,
    pub valid_through: CalendarDate,
    pub days: Vec<LiturgicalDay>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawStoredLiturgicalCalendar {
    calendar: String,
    timezone: String,
    fetched_at: FetchedAt,
    valid_from: CalendarDate,
    valid_through: CalendarDate,
    days: Vec<LiturgicalDay>,
}

impl TryFrom<RawStoredLiturgicalCalendar> for StoredLiturgicalCalendar {
    type Error = DomainError;

    fn try_from(raw: RawStoredLiturgicalCalendar) -> Result<Self, Self::Error> {
        if raw.calendar != CALENDAR_ID {
            return Err(DomainError::InvalidCalendarId);
        }
        if raw.timezone != TIMEZONE_ID {
            return Err(DomainError::InvalidTimezone);
        }
        if raw.days.is_empty() {
            return Err(DomainError::EmptyDays);
        }
        Ok(Self {
            calendar: raw.calendar,
            timezone: raw.timezone,
            fetched_at: raw.fetched_at,
            valid_from: raw.valid_from,
            valid_through: raw.valid_through,
            days: raw.days,
        })
    }
}

impl StoredLiturgicalCalendar {
    /// Constructs a validated calendar from sorted, non-empty days.
    ///
    /// # Errors
    /// Returns [`DomainError::EmptyDays`] if `days` is empty.
    pub fn new(
        fetched_at: FetchedAt,
        valid_from: CalendarDate,
        valid_through: CalendarDate,
        days: Vec<LiturgicalDay>,
    ) -> Result<Self, DomainError> {
        if days.is_empty() {
            return Err(DomainError::EmptyDays);
        }
        Ok(Self {
            calendar: CALENDAR_ID.to_owned(),
            timezone: TIMEZONE_ID.to_owned(),
            fetched_at,
            valid_from,
            valid_through,
            days,
        })
    }

    #[must_use]
    pub fn with_stale(&self, stale: bool) -> LiturgicalCalendarResponse<'_> {
        LiturgicalCalendarResponse {
            calendar: &self.calendar,
            timezone: &self.timezone,
            fetched_at: &self.fetched_at,
            valid_from: self.valid_from,
            valid_through: self.valid_through,
            days: &self.days,
            stale,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiturgicalCalendarResponse<'a> {
    pub calendar: &'a str,
    pub timezone: &'a str,
    pub fetched_at: &'a FetchedAt,
    pub valid_from: CalendarDate,
    pub valid_through: CalendarDate,
    pub days: &'a [LiturgicalDay],
    pub stale: bool,
}
