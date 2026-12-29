use std::fmt;

use crate::{Date, Money, MoneyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceSign {
    PurchasesPositive,
    PurchasesNegative,
}

#[derive(Clone)]
pub struct Transaction {
    transaction_date: Option<Date>,
    posting_date: Date,
    description: String,
    source_amount: Money,
    customer_amount: Money,
}

impl Transaction {
    pub fn new(
        transaction_date: Option<Date>,
        posting_date: Date,
        description: String,
        source_amount: Money,
        source_sign: SourceSign,
    ) -> Result<Self, MoneyError> {
        let customer_amount = match source_sign {
            SourceSign::PurchasesPositive => source_amount.checked_neg()?,
            SourceSign::PurchasesNegative => source_amount,
        };
        Ok(Self {
            transaction_date,
            posting_date,
            description,
            source_amount,
            customer_amount,
        })
    }

    #[must_use]
    pub fn transaction_date(&self) -> Option<Date> {
        self.transaction_date
    }

    #[must_use]
    pub fn posting_date(&self) -> Date {
        self.posting_date
    }

    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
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
