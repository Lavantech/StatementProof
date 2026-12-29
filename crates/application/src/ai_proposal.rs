use std::collections::BTreeMap;
use std::fmt;

use statementproof_domain::{Currency, Fingerprint};

use crate::{ParsedStatement, PrintedPage, StatementEvidence, StoreProblem};

pub type ProposedPages = BTreeMap<usize, Vec<ProposedTransaction>>;

pub trait TransactionProposer {
    fn propose(&self, page: &PrintedPage) -> Result<Vec<ProposedTransaction>, AiProblem>;
}

pub trait ProposalReader {
    fn read_proposals(
        &self,
        evidence: &StatementEvidence,
        currency: Currency,
        proposals: &[ProposedTransaction],
    ) -> ParsedStatement;
}

pub trait ProposalStore {
    fn proposals(&self, pdf: &Fingerprint) -> Result<ProposedPages, StoreProblem>;

    fn record_proposals(
        &mut self,
        pdf: &Fingerprint,
        page: usize,
        proposals: &[ProposedTransaction],
    ) -> Result<(), StoreProblem>;

    fn discard_proposals(&mut self, pdf: &Fingerprint) -> Result<(), StoreProblem>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProblem {
    Unavailable,
    Refused,
    Declined,
    AnswerUnusable,
}

impl AiProblem {
    pub(crate) fn is_the_same_for_every_file(self) -> bool {
        match self {
            Self::Unavailable | Self::Refused => true,
            Self::Declined | Self::AnswerUnusable => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    IncreasesDebt,
    ReducesDebt,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProposedTransaction {
    pub first_line: usize,
    pub last_line: usize,
    pub transaction_date: Option<String>,
    pub posting_date: Option<String>,
    pub description: String,
    pub amount: String,
    pub direction: Direction,
}

impl fmt::Debug for ProposedTransaction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProposedTransaction")
            .field("first_line", &self.first_line)
            .field("last_line", &self.last_line)
            .finish_non_exhaustive()
    }
}
