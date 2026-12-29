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

impl ConfirmedFacts {
    #[must_use]
    pub fn answers(&self, fact: MissingFact) -> bool {
        match fact {
            MissingFact::Columns => self.columns.is_some(),
            MissingFact::Currency => self.currency.is_some(),
            MissingFact::DateOrder => self.date_order.is_some(),
            MissingFact::SourceSign => self.source_sign.is_some(),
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
    NeedsConfirmation(Vec<MissingFact>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingFact {
    Columns,
    Currency,
    DateOrder,
    SourceSign,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedStatement {
    pub header_line: Option<u64>,
    pub unused_columns: Vec<String>,
    pub rows: Vec<ParsedRow>,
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
