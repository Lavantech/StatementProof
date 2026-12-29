use std::collections::BTreeSet;
use std::fmt;

use statementproof_domain::Fingerprint;

use crate::{Correction, ReviewCause, StatementKey, StoreProblem, VerifiedStatement};

const JOB_ID_LENGTH: usize = 32;

pub trait JobStore {
    fn start_job(&mut self, items: &[SourceSet]) -> Result<JobId, StoreProblem>;

    fn job(&self, id: &JobId) -> Result<Option<Job>, StoreProblem>;

    fn latest_job(&self) -> Result<Option<Job>, StoreProblem>;

    fn finish_item(
        &mut self,
        job: &JobId,
        position: usize,
        result: &ItemResult,
    ) -> Result<(), StoreProblem>;
}

pub type SourceSet = BTreeSet<Fingerprint>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobId {
    id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: JobId,
    pub items: Vec<JobItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobItem {
    pub sources: SourceSet,
    pub outcome: Option<ItemOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemOutcome {
    Recorded(StatementKey),
    Unchanged(StatementKey),
    Corrected(StatementKey),
    NeedsReview(BTreeSet<ReviewCause>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemResult {
    New(VerifiedStatement),
    Unchanged(StatementKey),
    Corrected(Correction),
    NeedsReview(BTreeSet<ReviewCause>),
}

impl JobId {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let is_lowercase_hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        (text.len() == JOB_ID_LENGTH && text.bytes().all(is_lowercase_hex)).then(|| Self {
            id: text.to_owned(),
        })
    }
}

impl fmt::Display for JobId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.id)
    }
}
