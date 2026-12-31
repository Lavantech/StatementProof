use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

const DECIMAL_PLACES: u32 = 2;

pub(crate) fn from_cents(cents: i64) -> Decimal {
    Decimal::new(cents, DECIMAL_PLACES)
}

pub(crate) fn to_cents(printed: &str) -> Option<i64> {
    let amount: Decimal = printed.parse().ok()?;
    let cents = amount.checked_mul(Decimal::ONE_HUNDRED)?;
    cents.is_integer().then(|| cents.to_i64()).flatten()
}
