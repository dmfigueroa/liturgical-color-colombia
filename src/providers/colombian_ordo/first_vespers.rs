use unicode_normalization::UnicodeNormalization;

use crate::domain::calendar::{Evening, EveningReason};

#[must_use]
pub fn strip_html(value: &str) -> String {
    let mut without_tags = String::with_capacity(value.len());
    let mut rest = value;

    while let Some(open_idx) = rest.find('<') {
        without_tags.push_str(&rest[..open_idx]);
        let after_open = &rest[open_idx + 1..];
        if let Some(close_idx) = after_open.find('>') {
            without_tags.push(' ');
            rest = &after_open[close_idx + 1..];
        } else {
            without_tags.push_str(&rest[open_idx..]);
            rest = "";
            break;
        }
    }
    without_tags.push_str(rest);

    let without_nbsp = replace_nbsp(&without_tags);
    let mut result = String::with_capacity(without_nbsp.len());
    for (idx, word) in without_nbsp.split_whitespace().enumerate() {
        if idx > 0 {
            result.push(' ');
        }
        result.push_str(word);
    }
    result
}

fn replace_nbsp(input: &str) -> String {
    const NEEDLE_LEN: usize = 6;
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if i + NEEDLE_LEN <= bytes.len() && bytes[i..i + NEEDLE_LEN].eq_ignore_ascii_case(b"&nbsp;")
        {
            out.push(' ');
            i += NEEDLE_LEN;
        } else if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

pub(crate) fn fold_spanish(value: &str) -> String {
    value
        .nfd()
        .filter(|ch| !('\u{0300}'..='\u{036f}').contains(ch))
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_ascii_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_first_vespers_phrase(folded: &str) -> bool {
    let mut search_from = 0;
    while let Some(rel) = folded[search_from..].find("primeras") {
        let start = search_from + rel;
        let before_ok = folded[..start]
            .chars()
            .next_back()
            .is_none_or(|ch| !is_ascii_word_char(ch));
        let after_primeras = start + "primeras".len();

        if before_ok {
            let trimmed = folded[after_primeras..].trim_start();
            let had_whitespace = trimmed.len() < folded.len() - after_primeras;
            if had_whitespace && let Some(after_visperas) = trimmed.strip_prefix("visperas") {
                let after_ok = after_visperas
                    .chars()
                    .next()
                    .is_none_or(|ch| !is_ascii_word_char(ch));
                if after_ok {
                    return true;
                }
            }
        }
        search_from = after_primeras;
    }
    false
}

#[must_use]
pub fn detect_evening_transition(office: &str) -> Evening {
    let folded = fold_spanish(&strip_html(office));
    if contains_first_vespers_phrase(&folded) {
        Evening {
            transitions_to_next_day: true,
            reason: Some(EveningReason::FirstVespers),
        }
    } else {
        Evening {
            transitions_to_next_day: false,
            reason: None,
        }
    }
}
