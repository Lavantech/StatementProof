use statementproof_domain::{Currency, Transaction};

use crate::{ProposedPages, StatementEvidence};

pub trait ProposalReader {
    fn read_proposals(
        &self,
        evidence: &StatementEvidence,
        currency: Currency,
        proposals: &ProposedPages,
    ) -> Vec<ProposedRow>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedRow {
    pub number: usize,
    pub outcome: Result<Transaction, RowProblem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowProblem {
    InvalidTransactionDate,
    InvalidPostingDate,
    InvalidAmount,
    InvalidForeignDetails,
    SignContradictsDirection,
    PostedBeforeTransacted,
}
