use std::collections::BTreeSet;

use base16ct::lower::encode_string;
use sha2::{Digest, Sha256};
use statementproof_application::{
    BlockedStatement, ItemResult, ReviewCause, ReviewItem, StatementGroup,
};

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
    pub(crate) asks_about_the_csv_first: bool,
    pub(crate) shows_transactions: bool,
}

pub(super) struct OpenItem<'a> {
    pub(super) item: &'a ReviewItem,
    pub(super) typed: Answers,
    pub(super) problem: Option<&'a Problem>,
    pub(super) causes: BTreeSet<ReviewCause>,
    pub(super) showing: Showing,
}

impl OpenItem<'_> {
    pub(super) fn groups(&self) -> impl Iterator<Item = &StatementGroup> {
        let blocked = match self.problem {
            Some(Problem::StillBlocked(blocked)) => Some(&blocked.group),
            _ => None,
        };
        blocked.into_iter().chain([&self.item.group])
    }
}

pub(crate) fn form_id(item: &ReviewItem) -> String {
    let decision = &item.next_decision;
    let mut hash = Sha256::new();
    for source in &decision.sources {
        hash.update(source.to_string());
    }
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
