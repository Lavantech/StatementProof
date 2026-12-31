use crate::{
    Assessment, AssessmentRules, OwnerDecision, OwnerDecisions, RefusedFile, StatementIntake,
    StatementPdf, StatementRecords, StoreProblem, assess_pdf,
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
    pub(crate) fn of(
        intake: StatementIntake,
        decisions: &OwnerDecisions,
        mut assess: impl FnMut(&StatementPdf) -> Result<Assessment, StoreProblem>,
    ) -> Result<Self, StoreProblem> {
        let items = intake.statements.into_iter().map(|pdf| {
            Ok(ReviewItem {
                assessment: assess(&pdf)?,
                next_decision: decisions.next(&pdf.fingerprint),
                pdf,
            })
        });
        Ok(Self {
            items: items.collect::<Result<_, StoreProblem>>()?,
            refused: intake.refused,
            other_files: intake.other_files,
        })
    }
}
