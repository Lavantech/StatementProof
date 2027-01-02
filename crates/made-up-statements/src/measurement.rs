use std::collections::BTreeSet;

use statementproof_application::{ItemResult, ProposedPages, ReviewCause};

use crate::{MadeUpStatement, Score};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurement {
    pub score: Score,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Right,
    WrongButPasses,
    Waits(BTreeSet<ReviewCause>),
}

impl Measurement {
    #[must_use]
    pub fn of(statement: &MadeUpStatement, reading: &ProposedPages, result: &ItemResult) -> Self {
        let score = Score::of_pages(&statement.pages, reading);
        let causes = match result {
            ItemResult::NeedsReview(causes) => causes.clone(),
            _ => BTreeSet::new(),
        };
        let verdict = if score.is_right() && causes.iter().copied().all(no_model_can_avoid) {
            Verdict::Right
        } else if causes.is_empty() {
            Verdict::WrongButPasses
        } else {
            Verdict::Waits(causes)
        };
        Self { score, verdict }
    }
}

fn no_model_can_avoid(cause: ReviewCause) -> bool {
    matches!(
        cause,
        ReviewCause::DirectionUnproven | ReviewCause::PostingDateMissing
    )
}
