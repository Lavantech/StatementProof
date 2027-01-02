use std::collections::BTreeSet;

use statementproof_application::{BlockedStatement, ItemResult, ReviewCause, ReviewItem};

use super::answers::Answers;
use super::form::form_id_from;

pub(crate) struct Refusal {
    pub(crate) answers: Answers,
    pub(crate) problem: Option<Problem>,
}

pub(crate) enum Problem {
    Unreadable(&'static str),
    StillBlocked(Box<BlockedStatement>),
}

pub(super) struct OpenItem<'a> {
    pub(super) item: &'a ReviewItem,
    pub(super) typed: Answers,
    pub(super) problem: Option<&'a Problem>,
    pub(super) causes: BTreeSet<ReviewCause>,
    pub(super) shows_transactions: bool,
}

impl OpenItem<'_> {
    pub(super) fn is_a_scan(&self) -> bool {
        let evidence = self.item.pdf.evidence.as_ref();
        evidence.is_ok_and(|evidence| evidence.is_scanned)
    }
}

pub(crate) fn form_id(item: &ReviewItem) -> String {
    let decision = &item.next_decision;
    form_id_from(&[decision.pdf.sha256(), &decision.revision.to_be_bytes()])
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
