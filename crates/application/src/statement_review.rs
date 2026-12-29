use std::collections::BTreeSet;

use crate::{
    AiProblem, Assessment, AssessmentRules, ItemOutcome, ItemResult, Job, JobStore, LeftOut,
    OwnerDecision, ReviewCause, SourceSet, StatementGroup, StatementIntake, StatementRecords,
    StoreProblem, assess_group, left_out,
};

#[derive(Debug, Clone)]
pub struct ReviewItem {
    pub group: StatementGroup,
    pub assessment: Assessment,
    pub next_decision: OwnerDecision,
    pub has_csv_answers: bool,
}

#[derive(Debug, Clone)]
pub struct StatementReview {
    pub items: Vec<ReviewItem>,
    pub left_out: LeftOut,
}

pub fn review_statements<S: StatementRecords + JobStore>(
    intake: StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &S,
) -> Result<StatementReview, StoreProblem> {
    let decisions = store.decisions()?;
    let latest_job = store.latest_job()?;
    let left_out = left_out(&intake, &decisions);
    let items = intake
        .groups
        .into_iter()
        .map(|group| {
            let sources = group.source_set();
            let confirmed = decisions.statement_facts(&sources);
            let assessment = assess_group(&group, &confirmed, rules, store)?;
            Ok(ReviewItem {
                assessment: name_ai_problem(assessment, &sources, latest_job.as_ref()),
                next_decision: decisions.next(&sources),
                has_csv_answers: !decisions.csv_answers_about(&sources).is_empty(),
                group,
            })
        })
        .collect::<Result<_, StoreProblem>>()?;
    Ok(StatementReview { items, left_out })
}

pub(crate) fn name_problem(causes: &mut BTreeSet<ReviewCause>, problem: ReviewCause) {
    if causes.remove(&ReviewCause::AiReadingUnfinished) {
        causes.insert(problem);
    }
}

fn name_ai_problem(
    mut assessment: Assessment,
    sources: &SourceSet,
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
        .filter(|item| item.sources == *sources)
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
