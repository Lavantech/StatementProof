use syncengine_domain::{Currency, SourceSign, Transaction};

pub trait StatementParser {
    fn parse(
        &self,
        document: &[u8],
        confirmed: &ConfirmedFacts,
    ) -> Result<ParsedStatement, StatementProblem>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfirmedFacts {
    pub columns: Option<Vec<String>>,
    pub currency: Option<Currency>,
    pub date_order: Option<DateOrder>,
    pub source_sign: Option<SourceSign>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateOrder {
    MonthFirst,
    DayFirst,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementProblem {
    UnrecognizedLayout,
    NeedsConfirmation(Vec<MissingFact>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingFact {
    Columns,
    Currency,
    DateOrder,
    SourceSign,
}

#[derive(Debug, Clone)]
pub struct ParsedStatement {
    pub header_line: Option<u64>,
    pub unused_columns: Vec<String>,
    pub rows: Vec<ParsedRow>,
}

#[derive(Debug, Clone)]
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
}
