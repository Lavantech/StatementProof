use icu_properties::props::{
    DefaultIgnorableCodePoint, GeneralCategory, GeneralCategoryGroup, QuotationMark,
};
use icu_properties::{CodePointMapData, CodePointSetData};

const LONGEST_TEXT: usize = 120;
const BLANK_SYMBOLS: [char; 3] = ['\u{2800}', '\u{FFFC}', '\u{1D159}'];

pub(super) fn quoted(text: &str) -> String {
    let line = one_line(text);
    let mut shown: String = line.chars().take(LONGEST_TEXT).collect();
    if shown.len() < line.len() {
        shown.push('…');
    }
    format!("\"{shown}\"")
}

pub(super) fn quoted_in_full(text: &str) -> String {
    format!("\"{}\"", one_line(text))
}

fn one_line(text: &str) -> String {
    let visible: String = text
        .chars()
        .map(|character| {
            if is_invisible(character) {
                ' '
            } else if CodePointSetData::new::<QuotationMark>().contains(character) {
                '\''
            } else {
                character
            }
        })
        .collect();
    let words: Vec<&str> = visible.split_whitespace().collect();
    words.join(" ")
}

fn is_invisible(character: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(character);
    BLANK_SYMBOLS.contains(&character)
        || GeneralCategoryGroup::Other.contains(category)
        || CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(character)
}

pub(super) fn first_of(mut lines: Vec<String>, most: usize) -> Vec<String> {
    let left = lines.len().saturating_sub(most);
    if left > 0 {
        lines.truncate(most);
        lines.push(format!("{left} more"));
    }
    lines
}
