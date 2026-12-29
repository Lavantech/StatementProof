use std::error::Error;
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

    pub fn checked_add(self, other: Self) -> Result<Self, MoneyError> {
        if self.currency != other.currency {
            return Err(MoneyError::CurrencyMismatch);
        }
        self.cents
            .checked_add(other.cents)
            .map(|cents| Self::from_cents(cents, self.currency))
            .ok_or(MoneyError::Overflow)
    }

    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        self.cents
            .checked_neg()
            .map(|cents| Self::from_cents(cents, self.currency))
            .ok_or(MoneyError::Overflow)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyError {
    CurrencyMismatch,
    Overflow,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::CurrencyMismatch => "amounts are in different currencies",
            Self::Overflow => "amount is too large to represent",
        })
    }
}

impl Error for MoneyError {}
