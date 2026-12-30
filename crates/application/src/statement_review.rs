use std::collections::BTreeSet;

use statementproof_domain::Fingerprint;

use crate::{
    AiProblem, Assessment, AssessmentRules, ItemOutcome, ItemResult, Job, JobStore, OwnerDecision,
    RefusedFile, ReviewCause, StatementIntake, StatementPdf, StatementRecords, StoreProblem,
    assess_pdf,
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

pub fn review_statements<S: StatementRecords + JobStore>(
    intake: StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &S,
) -> Result<StatementReview, StoreProblem> {
    let decisions = store.decisions()?;
    let latest_job = store.latest_job()?;
    let items = intake
        .statements
        .into_iter()
        .map(|pdf| {
            let assessment = assess_pdf(&pdf, &decisions, rules, store)?;
            Ok(ReviewItem {
                assessment: name_ai_problem(assessment, &pdf.fingerprint, latest_job.as_ref()),
                next_decision: decisions.next(&pdf.fingerprint),
                pdf,
            })
        })
        .collect::<Result<_, StoreProblem>>()?;
    Ok(StatementReview {
        items,
        refused: intake.refused,
        other_files: intake.other_files,
    })
}

pub(crate) fn name_problem(causes: &mut BTreeSet<ReviewCause>, problem: ReviewCause) {
    if causes.remove(&ReviewCause::AiReadingUnfinished) {
        causes.insert(problem);
    }
}

fn name_ai_problem(
    mut assessment: Assessment,
    pdf: &Fingerprint,
    latest_job: Option<&Job>,
) -> Assessment {
    let ItemResult::NeedsReview(causes) = &mut assessment.result else {
        return assessment;
    };
    let known_problems = [
        AiProblem::Unavailable,
        AiProblem::Refused,
        AiProblem::Declined,
        AiProblem::AnswerUnusable,
    ]
    .map(ReviewCause::from);
    let problem = latest_job
        .into_iter()
        .flat_map(|job| &job.items)
        .filter(|item| item.pdf == *pdf)
        .find_map(|item| match &item.outcome {
            Some(ItemOutcome::NeedsReview(causes)) => {
                known_problems.iter().find(|cause| causes.contains(cause))
            }
            _ => None,
        });
    if let Some(problem) = problem {
        name_problem(causes, *problem);
    }
    assessment
}
