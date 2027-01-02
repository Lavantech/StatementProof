use std::collections::BTreeSet;

use crate::{
    Assessment, AssessmentRules, ItemResult, OwnerDecision, OwnerDecisions, RefusedFile,
    StatementIntake, StatementKey, StatementPdf, StatementRecords, StoreProblem, assess_pdf,
};

#[derive(Debug, Clone)]
pub struct ReviewItem {
    pub pdf: StatementPdf,
    pub assessment: Assessment,
    pub next_decision: OwnerDecision,
}

#[derive(Debug, Clone)]
pub struct StatementReview {
    pub items: Vec<ReviewItem>,
    pub refused: Vec<RefusedFile>,
    pub other_files: usize,
}

pub fn review_statements(
    intake: StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &impl StatementRecords,
) -> Result<StatementReview, StoreProblem> {
    let decisions = store.decisions()?;
    StatementReview::of(intake, &decisions, |pdf| {
        assess_pdf(pdf, &decisions, rules, store)
    })
}

impl StatementReview {
    #[must_use]
    pub fn recorded(&self) -> BTreeSet<&StatementKey> {
        let results = self.items.iter().map(|item| &item.assessment.result);
        let recorded = results.filter_map(|result| match result {
            ItemResult::New(statement) => Some(&statement.contents().key),
            ItemResult::Unchanged(key) => Some(key),
            ItemResult::Corrected(correction) => Some(&correction.corrects.key),
            ItemResult::NeedsReview(_) => None,
        });
        recorded.collect()
    }

    pub(crate) fn of(
        intake: StatementIntake,
        decisions: &OwnerDecisions,
        mut assess: impl FnMut(&StatementPdf) -> Result<Assessment, StoreProblem>,
    ) -> Result<Self, StoreProblem> {
        let mut items = Vec::with_capacity(intake.statements.len());
        for pdf in intake.statements {
            items.push(ReviewItem {
                assessment: assess(&pdf)?,
                next_decision: decisions.next(&pdf.fingerprint),
                pdf,
            });
        }
        Ok(Self {
            items,
            refused: intake.refused,
            other_files: intake.other_files,
        })
    }
}
