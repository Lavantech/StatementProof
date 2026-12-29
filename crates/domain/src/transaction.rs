use std::fmt;

use crate::{Date, Money, MoneyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceSign {
    PurchasesPositive,
    PurchasesNegative,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EntryDates {
    Posted(Date),
    Transacted(Date),
    Both { transacted: Date, posted: Date },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Transaction {
    source_id: Option<String>,
    dates: EntryDates,
    description: String,
    source_type: Option<String>,
    source_amount: Money,
    customer_amount: Money,
}

impl Transaction {
    pub fn new(
        source_id: Option<String>,
        dates: EntryDates,
        description: String,
        source_type: Option<String>,
        source_amount: Money,
        source_sign: SourceSign,
    ) -> Result<Self, MoneyError> {
        let customer_amount = match source_sign {
            SourceSign::PurchasesPositive => source_amount.checked_neg()?,
            SourceSign::PurchasesNegative => source_amount,
        };
        Ok(Self {
            source_id,
            dates,
            description,
            source_type,
            source_amount,
            customer_amount,
        })
    }

    #[must_use]
    pub fn source_id(&self) -> Option<&str> {
        self.source_id.as_deref()
    }

    #[must_use]
    pub fn transaction_date(&self) -> Option<Date> {
        match self.dates {
            EntryDates::Posted(_) => None,
            EntryDates::Transacted(date)
            | EntryDates::Both {
                transacted: date, ..
            } => Some(date),
        }
    }

    #[must_use]
    pub fn posting_date(&self) -> Option<Date> {
        match self.dates {
            EntryDates::Transacted(_) => None,
            EntryDates::Posted(date) | EntryDates::Both { posted: date, .. } => Some(date),
        }
    }

    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    #[must_use]
    pub fn source_type(&self) -> Option<&str> {
        self.source_type.as_deref()
    }

    #[must_use]
    pub fn source_amount(&self) -> Money {
        self.source_amount
    }

    #[must_use]
    pub fn customer_amount(&self) -> Money {
        self.customer_amount
    }
}

impl fmt::Debug for Transaction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Transaction")
            .finish_non_exhaustive()
    }
}
