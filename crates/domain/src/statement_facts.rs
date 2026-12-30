use std::fmt;

use crate::{Date, Money};

const VISIBLE_DIGITS: usize = 4;
const HOURS_IN_A_DAY: i64 = 24;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MaskedAccount {
    last_digits: String,
}

impl MaskedAccount {
    #[must_use]
    pub fn from_printed(number: &str) -> Option<Self> {
        let mut last_digits: Vec<char> = number
            .chars()
            .rev()
            .filter(char::is_ascii_digit)
            .take(VISIBLE_DIGITS)
            .collect();
        last_digits.reverse();
        (last_digits.len() == VISIBLE_DIGITS).then(|| Self {
            last_digits: last_digits.into_iter().collect(),
        })
    }

    #[must_use]
    pub fn last_digits(&self) -> &str {
        &self.last_digits
    }
}

impl fmt::Debug for MaskedAccount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MaskedAccount")
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StatementPeriod {
    first: Date,
    last: Date,
}

impl StatementPeriod {
    #[must_use]
    pub fn new(first: Date, last: Date) -> Option<Self> {
        (first <= last).then_some(Self { first, last })
    }

    #[must_use]
    pub fn first(self) -> Date {
        self.first
    }

    #[must_use]
    pub fn last(self) -> Date {
        self.last
    }

    #[must_use]
    pub fn contains(self, date: Date) -> bool {
        (self.first..=self.last).contains(&date)
    }

    #[must_use]
    pub fn days_left_after(self, date: Date) -> i64 {
        date.duration_until(self.last).as_hours() / HOURS_IN_A_DAY
    }

    #[must_use]
    pub fn days_before(self, later: Self) -> Option<Self> {
        Self::new(self.last.tomorrow().ok()?, later.first.yesterday().ok()?)
    }

    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        self.first <= other.last && other.first <= self.last
    }
}

impl fmt::Debug for StatementPeriod {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StatementPeriod")
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AmountOwed {
    cents: i64,
}

impl AmountOwed {
    #[must_use]
    pub fn from_cents(cents: i64) -> Self {
        Self { cents }
    }

    #[must_use]
    pub fn cents(self) -> i64 {
        self.cents
    }

    #[must_use]
    pub fn after(self, customer_amount: Money) -> Option<Self> {
        let cents = self.cents.checked_sub(customer_amount.cents())?;
        Some(Self { cents })
    }
}

impl fmt::Debug for AmountOwed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("AmountOwed").finish_non_exhaustive()
    }
}
