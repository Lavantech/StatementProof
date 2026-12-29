use statementproof_domain::SourceSign;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    MoneyOut,
    MoneyIn,
}

fn direction(source_type: &str) -> Option<Direction> {
    match source_type.trim().to_lowercase().as_str() {
        "purchase" | "sale" | "cash advance" | "withdrawal" | "fee" | "interest charge"
        | "service charge" | "debit" => Some(Direction::MoneyOut),
        "refund" | "return" | "deposit" | "credit" => Some(Direction::MoneyIn),
        _ => None,
    }
}

fn sign_that_fits(direction: Direction, cents: i64) -> Option<SourceSign> {
    match (direction, cents.signum()) {
        (Direction::MoneyOut, 1) | (Direction::MoneyIn, -1) => Some(SourceSign::PurchasesPositive),
        (Direction::MoneyOut, -1) | (Direction::MoneyIn, 1) => Some(SourceSign::PurchasesNegative),
        _ => None,
    }
}

pub(crate) fn establish_source_sign(amounts: &[(Option<&str>, i64)]) -> Option<SourceSign> {
    let nonzero = || amounts.iter().filter(|(_, cents)| *cents != 0);
    if nonzero().next().is_none() {
        return Some(SourceSign::PurchasesPositive);
    }
    let evidence: Vec<Option<SourceSign>> = nonzero()
        .map(|(source_type, cents)| {
            direction((*source_type)?).and_then(|direction| sign_that_fits(direction, *cents))
        })
        .collect();
    let both_signs_appear =
        nonzero().any(|(_, cents)| *cents > 0) && nonzero().any(|(_, cents)| *cents < 0);
    if !both_signs_appear && evidence.contains(&None) {
        return None;
    }
    let mut established = evidence.into_iter().flatten();
    let first = established.next()?;
    established.all(|sign| sign == first).then_some(first)
}

pub(crate) fn sign_contradicts_type(source_type: &str, cents: i64, sign: SourceSign) -> bool {
    let direction = match source_type.trim().to_lowercase().as_str() {
        "payment" => Some(Direction::MoneyIn),
        _ => direction(source_type),
    };
    direction
        .and_then(|direction| sign_that_fits(direction, cents))
        .is_some_and(|fitting| fitting != sign)
}
