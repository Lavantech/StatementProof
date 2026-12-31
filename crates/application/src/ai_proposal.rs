use statementproof_domain::{Fingerprint, ForeignDetails, private_debug};
use std::collections::{BTreeMap, BTreeSet};

use crate::StoreProblem;

pub type ProposedPages = BTreeMap<usize, Vec<ProposedTransaction>>;

pub trait ProposalStore {
    fn proposals(&self, pdf: &Fingerprint) -> Result<ProposedPages, StoreProblem>;

    fn pages_read(&self, pdf: &Fingerprint) -> Result<BTreeSet<usize>, StoreProblem>;

    fn record_proposals(
        &mut self,
        pdf: &Fingerprint,
        page: usize,
        proposals: &[ProposedTransaction],
    ) -> Result<(), StoreProblem>;

    fn discard_proposals(&mut self, pdf: &Fingerprint) -> Result<(), StoreProblem>;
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
    pub foreign: ForeignDetails,
}

private_debug!(ProposedTransaction {
    first_line,
    last_line
});
