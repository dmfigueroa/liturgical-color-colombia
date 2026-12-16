use std::collections::HashSet;

use serde_json::Value;

use crate::domain::calendar::{
    CalendarDate, Celebration, DayColors, DomainError, FetchedAt, LiturgicalColor, LiturgicalDay,
    StoredLiturgicalCalendar,
};

use super::first_vespers::{detect_evening_transition, fold_spanish, strip_html};
use super::schema::{CecDayDto, CecResponseDto, NullableText};

fn map_color(part: &str) -> LiturgicalColor {
    match fold_spanish(part.trim()).as_str() {
        "verde" => LiturgicalColor::Green,
        "blanco" => LiturgicalColor::White,
        "rojo" => LiturgicalColor::Red,
        "morado" | "violeta" => LiturgicalColor::Violet,
        "rosa" => LiturgicalColor::Rose,
        "negro" => LiturgicalColor::Black,
        _ => LiturgicalColor::Unknown,
    }
}

fn split_color_label(source_label: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut segment_start = 0;
    let mut iter = source_label.char_indices().peekable();

    while let Some((idx, ch)) = iter.next() {
        if !ch.is_whitespace() {
            continue;
        }
        let ws_start = idx;
        while let Some(&(_, next_ch)) = iter.peek() {
            if next_ch.is_whitespace() {
                iter.next();
            } else {
                break;
            }
        }
        let Some(&(conj_idx, conj_ch)) = iter.peek() else {
            break;
        };
        if matches!(conj_ch, 'o' | 'O' | 'u' | 'U' | 'y' | 'Y' | '/') {
            let after_conj = conj_idx + conj_ch.len_utf8();
            let rest = &source_label[after_conj..];
            let trimmed_rest = rest.trim_start();
            let trailing_ws = rest.len() - trimmed_rest.len();
            if trailing_ws > 0 {
                parts.push(&source_label[segment_start..ws_start]);
                let next_segment = after_conj + trailing_ws;
                segment_start = next_segment;
                while let Some(&(pos, _)) = iter.peek() {
                    if pos < next_segment {
                        iter.next();
                    } else {
                        break;
                    }
                }
            }
        }
    }

    parts.push(&source_label[segment_start..]);
    parts
}

#[must_use]
pub fn normalize_colors(source_label: &str) -> DayColors {
    let mut mapped = split_color_label(source_label).into_iter().map(map_color);
    let primary = mapped.next().unwrap_or(LiturgicalColor::Unknown);

    let mut alternatives = Vec::new();
    for color in mapped {
        if color != primary && !alternatives.contains(&color) {
            alternatives.push(color);
        }
    }

    DayColors {
        primary,
        alternatives,
        source_label: source_label.to_owned(),
    }
}

fn clean_text_str(value: &str) -> Option<String> {
    let cleaned = strip_html(value);
    if cleaned.is_empty() || cleaned.eq_ignore_ascii_case("null") {
        None
    } else {
        Some(cleaned)
    }
}

fn clean_nullable_text(value: Option<&NullableText>) -> Option<String> {
    match value {
        Some(NullableText::Number(num)) => Some(num.to_string()),
        Some(NullableText::Text(text)) => clean_text_str(text),
        Some(NullableText::Null) | None => None,
    }
}

fn clean_json_text(value: &Value) -> Option<String> {
    match value {
        Value::Number(num) => Some(num.to_string()),
        Value::String(text) => clean_text_str(text),
        _ => None,
    }
}

fn saint_names(value: Option<&Value>) -> Vec<String> {
    let Some(raw) = value else {
        return Vec::new();
    };
    let decoded_owned;
    let decoded = match raw {
        Value::String(serialized) => match serde_json::from_str::<Value>(serialized) {
            Ok(parsed) => {
                decoded_owned = parsed;
                &decoded_owned
            }
            Err(_) => return Vec::new(),
        },
        other => other,
    };

    let Some(entries) = decoded.as_array() else {
        return Vec::new();
    };

    entries
        .iter()
        .filter_map(|entry| {
            entry
                .as_object()?
                .get("nombresanto")
                .and_then(clean_json_text)
        })
        .collect()
}

fn normalize_day(day: &CecDayDto) -> Result<LiturgicalDay, DomainError> {
    let date = CalendarDate::parse(&day.fecha)?;
    let source_label = clean_nullable_text(day.colores_dia.as_ref())
        .or_else(|| clean_nullable_text(day.color_1.as_ref()))
        .unwrap_or_else(|| "Desconocido".to_owned());

    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for name in saint_names(day.celebracion_santo.as_ref()) {
        if seen.insert(name.clone()) {
            names.push(name);
        }
    }
    if let Some(named_celebration) = clean_nullable_text(day.nombre_celebracion.as_ref())
        && seen.insert(named_celebration.clone())
    {
        names.push(named_celebration);
    }

    let office = clean_nullable_text(day.oficio.as_ref()).unwrap_or_default();

    Ok(LiturgicalDay {
        date,
        season: clean_nullable_text(day.tiempo_liturgico.as_ref()),
        celebration: Celebration {
            rank: clean_nullable_text(day.celebracion.as_ref()),
            names,
        },
        colors: normalize_colors(&source_label),
        evening: detect_evening_transition(&office),
    })
}

/// Normalizes a validated CEC API response into a sorted, bounded liturgical calendar.
///
/// # Errors
/// Returns [`DomainError`] if any day has an invalid date or the response contains no days.
pub fn normalize_cec_calendar(
    response: &CecResponseDto,
    fetched_at: FetchedAt,
) -> Result<StoredLiturgicalCalendar, DomainError> {
    let mut days = Vec::with_capacity(response.data.len());
    for raw_day in &response.data {
        days.push(normalize_day(raw_day)?);
    }
    days.sort_by_key(|day| day.date);

    let (Some(first), Some(last)) = (days.first(), days.last()) else {
        return Err(DomainError::EmptyDays);
    };

    StoredLiturgicalCalendar::new(fetched_at, first.date, last.date, days)
}
