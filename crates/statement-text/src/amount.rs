use rust_decimal::{Decimal, prelude::ToPrimitive};

#[must_use]
pub fn parse_cents(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Some(inside) = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
    {
        return parse_unsigned_cents(inside.strip_prefix('$').unwrap_or(inside))?.checked_neg();
    }
    let unsigned = text.trim_start_matches(['-', '+', '$']);
    match text.strip_suffix(unsigned)? {
        "" | "$" | "+" | "+$" | "$+" => parse_unsigned_cents(unsigned),
        "-" | "-$" | "$-" => parse_unsigned_cents(unsigned)?.checked_neg(),
        _ => None,
    }
}

fn parse_unsigned_cents(text: &str) -> Option<i64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = if whole.contains(',') {
        join_thousands(whole)?
    } else {
        whole.to_owned()
    };
    if !only_digits(&digits) || !only_digits(fraction) {
        return None;
    }
    Decimal::from_str_exact(&format!("{digits}.{fraction}"))
        .ok()?
        .checked_mul(Decimal::ONE_HUNDRED)
        .filter(Decimal::is_integer)?
        .to_i64()
}

fn join_thousands(whole: &str) -> Option<String> {
    let mut groups = whole.split(',');
    let first_is_valid = groups
        .next()
        .is_some_and(|first| (1..=3).contains(&first.len()));
    (first_is_valid && groups.all(|group| group.len() == 3)).then(|| whole.replace(',', ""))
}

fn only_digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}
