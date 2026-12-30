use std::collections::BTreeSet;

use statementproof_domain::{Currency, SourceSign, Transaction};

use crate::{StatementField, UnknownColumns};

pub trait StatementParser {
    fn parse(
        &self,
        document: &[u8],
        confirmed: &ConfirmedFacts,
    ) -> Result<ParsedStatement, StatementProblem>;

    fn amounts_in(&self, document: &[u8]) -> BTreeSet<u64>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfirmedFacts {
    pub columns: Option<ConfirmedColumns>,
    pub currency: Option<Currency>,
    pub date_order: Option<DateOrder>,
    pub source_sign: Option<SourceSign>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmedColumns {
    Named(Vec<String>),
    Matched(Vec<MatchedColumn>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedColumn {
    pub name: String,
    pub field: Option<StatementField>,
}

impl ConfirmedFacts {
    #[must_use]
    pub fn answers(&self, fact: MissingFact) -> bool {
        match fact {
            MissingFact::Columns => self.columns.is_some(),
            MissingFact::Currency => self.currency.is_some(),
            MissingFact::DateOrder => self.date_order.is_some(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateOrder {
    MonthFirst,
    DayFirst,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementProblem {
    UnrecognizedLayout,
    TooManyLines,
    UnknownColumns(UnknownColumns),
    NeedsConfirmation(Vec<MissingFact>),
    DirectionUnknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingFact {
    Columns,
    Currency,
    DateOrder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedStatement {
    pub header_line: Option<u64>,
    pub unused_columns: Vec<String>,
    pub rows: Vec<ParsedRow>,
}

impl ParsedStatement {
    pub(crate) fn is_unreadable(&self) -> bool {
        !self.rows.is_empty() && self.unread_rows() == self.rows.len()
    }

    pub(crate) fn unread_rows(&self) -> usize {
        self.rows.iter().filter(|row| row.outcome.is_err()).count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRow {
    pub line: u64,
    pub outcome: Result<Transaction, RowProblem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowProblem {
    UnreadableText,
    WrongColumnCount,
    InvalidTransactionDate,
    InvalidPostingDate,
    MissingDescription,
    InvalidAmount,
    UnclearDebitOrCredit,
    UnsupportedCurrency,
    SignContradictsType,
    SignContradictsDirection,
    PostedBeforeTransacted,
}
