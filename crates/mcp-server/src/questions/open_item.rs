use std::collections::BTreeSet;

use base16ct::lower::encode_string;
use sha2::{Digest, Sha256};
use statementproof_application::{BlockedStatement, ItemResult, ReviewCause, ReviewItem};

use super::answers::Answers;

const ID_LENGTH: usize = 16;

#[derive(Clone)]
pub(crate) struct Refusal {
    pub(crate) answers: Answers,
    pub(crate) problem: Option<Problem>,
}

#[derive(Clone)]
pub(crate) enum Problem {
    Unreadable(&'static str),
    StillBlocked(Box<BlockedStatement>),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Showing {
    pub(crate) uses_ai: bool,
    pub(crate) shows_transactions: bool,
}

pub(super) struct OpenItem<'a> {
    pub(super) item: &'a ReviewItem,
    pub(super) typed: Answers,
    pub(super) problem: Option<&'a Problem>,
    pub(super) causes: BTreeSet<ReviewCause>,
    pub(super) showing: Showing,
}

pub(crate) fn form_id(item: &ReviewItem) -> String {
    let decision = &item.next_decision;
    let mut hash = Sha256::new();
    hash.update(decision.pdf.sha256());
    hash.update(decision.revision.to_be_bytes());
    encode_string(&hash.finalize())
        .chars()
        .take(ID_LENGTH)
        .collect()
}

pub(crate) fn open_causes(item: &ReviewItem) -> BTreeSet<ReviewCause> {
    causes_of(&item.assessment.result)
}

pub(super) fn causes_of(result: &ItemResult) -> BTreeSet<ReviewCause> {
    match result {
        ItemResult::NeedsReview(causes) => causes.clone(),
        ItemResult::New(_) | ItemResult::Unchanged(_) | ItemResult::Corrected(_) => BTreeSet::new(),
    }
}
