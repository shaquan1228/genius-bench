use std::collections::BTreeSet;

pub(crate) fn word_count(text: &str) -> i64 {
    text.split(is_word_separator)
        .filter(|word| !word.is_empty())
        .count() as i64
}

fn is_word_separator(character: char) -> bool {
    matches!(
        character,
        '\u{9}'..='\u{d}'
            | '\u{1c}'..='\u{20}'
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

pub(crate) fn valid_name(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

pub(crate) fn unique<'a>(values: impl IntoIterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    values.into_iter().all(|item| seen.insert(item))
}

pub(crate) fn reaches_nesting_limit(depth: usize) -> bool {
    depth >= crate::NESTING_LIMIT
}
