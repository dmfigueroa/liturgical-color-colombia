use liturgical_color_colombia::domain::calendar::{
    DayColors, Evening, EveningReason, LiturgicalColor,
};
use liturgical_color_colombia::providers::colombian_ordo::first_vespers::detect_evening_transition;
use liturgical_color_colombia::providers::colombian_ordo::normalizer::normalize_colors;

#[test]
fn normalizes_single_spanish_colors() {
    let cases = [
        ("Verde", LiturgicalColor::Green),
        ("Blanco", LiturgicalColor::White),
        ("Rojo", LiturgicalColor::Red),
        ("Morado", LiturgicalColor::Violet),
        ("Violeta", LiturgicalColor::Violet),
        ("Rosa", LiturgicalColor::Rose),
        ("Negro", LiturgicalColor::Black),
        ("Azul", LiturgicalColor::Unknown),
    ];

    for (source, primary) in cases {
        assert_eq!(
            normalize_colors(source),
            DayColors {
                primary,
                alternatives: vec![],
                source_label: source.to_owned(),
            }
        );
    }
}

#[test]
fn separates_primary_color_from_alternatives() {
    assert_eq!(
        normalize_colors("Verde o Blanco"),
        DayColors {
            primary: LiturgicalColor::Green,
            alternatives: vec![LiturgicalColor::White],
            source_label: "Verde o Blanco".to_owned(),
        }
    );
}

#[test]
fn splits_all_supported_color_conjunctions_and_deduplicates() {
    assert_eq!(
        normalize_colors("Morado / Violeta y Blanco u Rojo o Blanco"),
        DayColors {
            primary: LiturgicalColor::Violet,
            alternatives: vec![LiturgicalColor::White, LiturgicalColor::Red],
            source_label: "Morado / Violeta y Blanco u Rojo o Blanco".to_owned(),
        }
    );
}

#[test]
fn detects_first_vespers_in_tolerant_html_text() {
    assert_eq!(
        detect_evening_transition(
            "<p>De la Memoria; Salt. 4ª semana<br>\n PRIMERAS VÍSPERAS del domingo.</p>",
        ),
        Evening {
            transitions_to_next_day: true,
            reason: Some(EveningReason::FirstVespers),
        }
    );
}

#[test]
fn does_not_infer_evening_transition_from_ordinary_office() {
    assert_eq!(
        detect_evening_transition("<p>Oficio ferial; Salt. 4ª semana</p>"),
        Evening {
            transitions_to_next_day: false,
            reason: None,
        }
    );
}
