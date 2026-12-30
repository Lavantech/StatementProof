use std::fmt;

use crate::{Date, Money};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EntryDates {
    Posted(Date),
    Transacted(Date),
    Both { transacted: Date, posted: Date },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Transaction {
    pub bank_id: Option<String>,
    pub dates: EntryDates,
    pub description: String,
    pub amount: Money,
}

impl Transaction {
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
}

impl fmt::Debug for Transaction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Transaction")
            .finish_non_exhaustive()
    }
}
