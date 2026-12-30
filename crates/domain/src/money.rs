use std::fmt;

use crate::Currency;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Money {
    cents: i64,
    currency: Currency,
}

impl Money {
    #[must_use]
    pub fn from_cents(cents: i64, currency: Currency) -> Self {
        Self { cents, currency }
    }

    #[must_use]
    pub fn cents(self) -> i64 {
        self.cents
    }

    #[must_use]
    pub fn currency(self) -> Currency {
        self.currency
    }
}

impl fmt::Debug for Money {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Money")
            .field("currency", &self.currency)
            .finish_non_exhaustive()
    }
}
