use std::fmt;

use strum::{EnumIter, EnumString, IntoStaticStr};

use crate::{AiProblem, DecisionStore, StoreProblem};

pub type ColumnMatch = Vec<Option<StatementField>>;

pub trait ColumnMatcher {
    fn match_columns(&self, names: &[String]) -> Result<ColumnMatch, AiProblem>;
}

pub trait ColumnMatchStore {
    fn proposed_match(&self, names: &[String]) -> Result<Option<ColumnMatch>, StoreProblem>;

    fn record_proposed_match(
        &mut self,
        names: &[String],
        proposed: &ColumnMatch,
    ) -> Result<(), StoreProblem>;
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, EnumString, IntoStaticStr,
)]
#[strum(serialize_all = "snake_case")]
pub enum StatementField {
    TransactionId,
    TransactionDate,
    PostingDate,
    Description,
    Type,
    Amount,
    Debit,
    Credit,
    Currency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeededColumn {
    Date,
    Description,
    Amount,
    Currency,
}

#[derive(Clone, PartialEq, Eq)]
pub struct UnknownColumns {
    pub columns: Vec<PrintedColumn>,
    pub missing: Vec<NeededColumn>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PrintedColumn {
    pub name: String,
    pub example: String,
    pub known_as: Option<StatementField>,
}

impl StatementField {
    #[must_use]
    pub fn code(self) -> &'static str {
        self.into()
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        code.parse().ok()
    }
}

impl UnknownColumns {
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.columns
            .iter()
            .map(|column| column.name.clone())
            .collect()
    }

    pub(crate) fn suggest(&self, earlier: Option<ColumnMatch>) -> ColumnMatch {
        let earlier = earlier.unwrap_or_default();
        self.columns
            .iter()
            .enumerate()
            .map(|(position, column)| {
                let known_as = column
                    .known_as
                    .filter(|_| !earlier.contains(&column.known_as));
                earlier.get(position).copied().flatten().or(known_as)
            })
            .collect()
    }
}

pub(crate) fn earlier_match(
    columns: &UnknownColumns,
    records: &(impl DecisionStore + ColumnMatchStore),
) -> Result<Option<ColumnMatch>, StoreProblem> {
    let names = columns.names();
    match records.decisions()?.confirmed_match(&names) {
        Some(confirmed) => Ok(Some(confirmed)),
        None => records.proposed_match(&names),
    }
}

impl fmt::Debug for UnknownColumns {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UnknownColumns")
            .field("missing", &self.missing)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PrintedColumn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PrintedColumn")
            .field("known_as", &self.known_as)
            .finish_non_exhaustive()
    }
}
