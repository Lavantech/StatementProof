use iso_currency::Currency;
use rust_decimal::Decimal;
use statementproof_domain::ForeignDetails;

use crate::amount::from_cents;

const LARGEST_DIFFERENCE_IN_PERCENT: Decimal = Decimal::ONE;

pub(crate) struct OriginalCurrency {
    pub(crate) code: &'static str,
    pub(crate) rate: Decimal,
}

impl OriginalCurrency {
    pub(crate) fn of(foreign: &ForeignDetails, charged_cents: i64) -> Option<Self> {
        let code = Currency::from_code(foreign.currency.as_deref()?)?.code();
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

fn decimal(printed: &str) -> Option<Decimal> {
    printed.replace(',', "").parse().ok()
}
