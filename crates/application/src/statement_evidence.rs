use std::fmt;

use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, StatementPeriod};

use crate::PrintedText;

pub trait EvidenceReader {
    fn read_evidence(&self, document: &[u8]) -> Result<StatementEvidence, EvidenceProblem>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceProblem {
    TooLarge,
    TooManyPages,
    TooMuchText,
    TookTooLong,
    TextLeftOut,
    PasswordProtected,
    Damaged,
    NoReadableText,
    NotACreditCardStatement,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Evidence<T> {
    Found { value: T, page: usize },
    NotFound,
    Conflicting { candidates: Vec<Candidate<T>> },
    Confirmed { value: T },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Candidate<T> {
    pub value: T,
    pub page: usize,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StatementEvidence {
    pub account: Evidence<MaskedAccount>,
    pub period: Evidence<StatementPeriod>,
    pub opening_balance: Evidence<AmountOwed>,
    pub closing_balance: Evidence<AmountOwed>,
    pub balance_date: Evidence<Date>,
    pub currency: Evidence<Currency>,
    pub entries: Vec<StatementEntry>,
    pub text: PrintedText,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StatementEntry {
    pub page: usize,
    pub line: usize,
    pub dates: PrintedDates,
    pub printed_cents: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PrintedDates {
    Unclear,
    One(Date),
    Two(Date, Date),
}

impl<T> Evidence<T> {
    pub fn found(&self) -> Option<&T> {
        match self {
            Self::Found { value, .. } | Self::Confirmed { value } => Some(value),
            Self::NotFound | Self::Conflicting { .. } => None,
        }
    }
}

impl<T> fmt::Debug for Evidence<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Found { page, .. } => formatter
                .debug_struct("Found")
                .field("page", page)
                .finish_non_exhaustive(),
            Self::NotFound => formatter.write_str("NotFound"),
            Self::Conflicting { candidates } => formatter
                .debug_struct("Conflicting")
                .field("candidates", candidates)
                .finish(),
            Self::Confirmed { .. } => formatter.write_str("Confirmed"),
        }
    }
}

impl<T> fmt::Debug for Candidate<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Candidate")
            .field("page", &self.page)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PrintedDates {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unclear => "Unclear",
            Self::One(_) => "One",
            Self::Two(..) => "Two",
        })
    }
}

impl fmt::Debug for StatementEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StatementEntry")
            .field("page", &self.page)
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for StatementEvidence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StatementEvidence")
            .finish_non_exhaustive()
    }
}
