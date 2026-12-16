use liturgical_color_colombia::domain::calendar::{CalendarDate, FetchedAt, LiturgicalColor};
use liturgical_color_colombia::providers::colombian_ordo::normalizer::normalize_cec_calendar;
use liturgical_color_colombia::providers::colombian_ordo::schema::CecResponseDto;

#[test]
fn produces_sorted_bounded_calendar_without_malformed_cec_values() {
    let raw = include_str!("fixtures/cec-response.json");
    let dto: CecResponseDto = serde_json::from_str(raw).unwrap();
    let calendar =
        normalize_cec_calendar(&dto, FetchedAt::parse("2026-08-22T13:00:00.000Z").unwrap())
            .unwrap();

    assert_eq!(
        calendar.valid_from,
        CalendarDate::parse("2026-08-19").unwrap()
    );
    assert_eq!(
        calendar.valid_through,
        CalendarDate::parse("2026-08-29").unwrap()
    );

    let dates: Vec<String> = calendar
        .days
        .iter()
        .map(|day| day.date.to_string())
        .collect();
    assert_eq!(dates, vec!["2026-08-19", "2026-08-22", "2026-08-29"]);

    assert_eq!(
        calendar.days[0].celebration.names,
        vec!["San Juan Eudes", "San Ezequiel Moreno Díaz"]
    );
    assert!(
        !calendar.days[0]
            .celebration
            .names
            .iter()
            .any(|n| n == "null")
    );
    assert!(calendar.days[1].evening.transitions_to_next_day);
    assert_eq!(calendar.days[2].colors.primary, LiturgicalColor::Red);
}

#[test]
fn ignores_malformed_serialized_saint_json_without_crashing() {
    let dto: CecResponseDto = serde_json::from_value(serde_json::json!({
        "success": true,
        "data": [
            {
                "fecha": "2026-08-20",
                "colores_dia": "Verde",
                "celebracion_santo": "[broken"
            }
        ]
    }))
    .unwrap();

    let calendar =
        normalize_cec_calendar(&dto, FetchedAt::parse("2026-08-22T13:00:00.000Z").unwrap())
            .unwrap();

    assert!(calendar.days[0].celebration.names.is_empty());
}

#[test]
fn rejects_unsuccessful_or_empty_cec_envelopes() {
    let unsuccessful = serde_json::from_value::<CecResponseDto>(serde_json::json!({
        "success": false,
        "data": [{ "fecha": "2026-08-20", "colores_dia": "Verde" }]
    }));
    assert!(unsuccessful.is_err());

    let empty = serde_json::from_value::<CecResponseDto>(serde_json::json!({
        "success": true,
        "data": []
    }));
    assert!(empty.is_err());
}

#[test]
fn rejects_invalid_date_during_normalization() {
    let dto: CecResponseDto = serde_json::from_value(serde_json::json!({
        "success": true,
        "data": [{ "fecha": "2026-02-30", "colores_dia": "Verde" }]
    }))
    .unwrap();

    let result =
        normalize_cec_calendar(&dto, FetchedAt::parse("2026-08-22T13:00:00.000Z").unwrap());
    assert!(result.is_err());
}
