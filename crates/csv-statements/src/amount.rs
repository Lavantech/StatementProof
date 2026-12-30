use statementproof_statement_text::parse_cents;

const SPACES: [char; 3] = [' ', '\u{a0}', '\u{202f}'];

pub(crate) fn read_cents(text: &str) -> Option<i64> {
    parse_cents(text).or_else(|| parse_cents(&with_decimal_point(text)?))
}

fn with_decimal_point(french: &str) -> Option<String> {
    let start = french.find(|character: char| character.is_ascii_digit())?;
    let (sign, number) = french.split_at(start);
    let (number, closing) = match number.strip_suffix(')') {
        Some(number) => (number, ")"),
        None => (number, ""),
    };
    let number = number.strip_suffix('$').unwrap_or(number);
    let number = number.trim_end_matches(SPACES);
    let (whole, fraction) = number.split_once(',').unwrap_or((number, "0"));
    let whole = join_thousands(whole)?;
    matches!(fraction.len(), 1 | 2).then(|| format!("{sign}{whole}.{fraction}{closing}"))
}

fn join_thousands(whole: &str) -> Option<String> {
    let groups: Vec<&str> = whole.split(SPACES).collect();
    let is_grouped = match groups.as_slice() {
        [first, others @ ..] if !others.is_empty() => {
            first.len() <= 3 && others.iter().all(|group| group.len() == 3)
        }
        _ => true,
    };
    is_grouped.then(|| groups.concat())
}
