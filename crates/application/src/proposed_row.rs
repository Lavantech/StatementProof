use statementproof_domain::{Currency, Transaction};

use crate::{ProposedTransaction, StatementEvidence};

pub trait ProposalReader {
    fn read_proposals(
        &self,
        evidence: &StatementEvidence,
        currency: Currency,
        proposals: &[ProposedTransaction],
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
    SignContradictsDirection,
    PostedBeforeTransacted,
}
