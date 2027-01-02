use statementproof_domain::parse_cents;

pub(crate) const MOST_WORDS_IN_AN_AMOUNT: usize = 3;

pub(crate) fn read_amount(text: &str) -> Option<i64> {
    let text = join_symbols(&text.replace(['–', '−'], "-").to_uppercase());
    let (text, marked_credit) = strip_mark(&text);
    let digits = text
        .trim_start_matches(['-', '$', '('])
        .trim_end_matches(')');
    let (_, cents) = digits.rsplit_once('.')?;
    if cents.len() != 2 {
        return None;
    }
    let cents = parse_cents(text)?;
    match (marked_credit, cents < 0) {
        (true, true) => None,
        (true, false) => cents.checked_neg(),
        (false, _) => Some(cents),
    }
}

fn join_symbols(text: &str) -> String {
    let mut joined = String::new();
    for word in text.split_whitespace() {
        let splits_a_number = joined.ends_with(|c: char| c.is_ascii_digit())
            && word.starts_with(|c: char| c.is_ascii_digit());
        if splits_a_number {
            joined.push(' ');
        }
        joined.push_str(word);
    }
    joined
}

fn strip_mark(text: &str) -> (&str, bool) {
    if let Some(rest) = text.strip_suffix("CR").or_else(|| text.strip_suffix('-')) {
        return (rest, true);
    }
    (text.strip_suffix("DR").unwrap_or(text), false)
}
