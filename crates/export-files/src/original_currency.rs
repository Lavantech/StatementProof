use rust_decimal::Decimal;
use statementproof_domain::ForeignDetails;

use crate::amount::from_cents;

const LETTERS_IN_A_CODE: usize = 3;
const LARGEST_DIFFERENCE_IN_PERCENT: Decimal = Decimal::ONE;

pub(crate) struct OriginalCurrency<'a> {
    pub(crate) code: &'a str,
    pub(crate) rate: Decimal,
}

impl<'a> OriginalCurrency<'a> {
    pub(crate) fn of(foreign: &'a ForeignDetails, charged_cents: i64) -> Option<Self> {
        let code = foreign.currency.as_deref().filter(|name| is_code(name))?;
        let amount = decimal(foreign.amount.as_deref()?)?;
        let rate = decimal(foreign.exchange_rate.as_deref()?)?;
        let charged = from_cents(charged_cents).abs();
        let difference = amount.checked_mul(rate)?.checked_sub(charged)?.abs();
        let largest_difference = charged.checked_mul(LARGEST_DIFFERENCE_IN_PERCENT)?;
        let turns_into_the_charge =
            difference.checked_mul(Decimal::ONE_HUNDRED)? <= largest_difference;
        turns_into_the_charge.then_some(Self { code, rate })
    }
}

fn is_code(name: &str) -> bool {
    name.len() == LETTERS_IN_A_CODE && name.bytes().all(|letter| letter.is_ascii_uppercase())
}

fn decimal(printed: &str) -> Option<Decimal> {
    printed.replace(',', "").parse().ok()
}
