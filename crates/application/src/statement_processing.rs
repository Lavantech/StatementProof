use std::collections::BTreeSet;
use std::ops::ControlFlow;

use syncengine_domain::ExtractionPlan;

use crate::{
    HistoryComparison, ItemResult, Job, JobId, JobStore, MissingPostingDates, ReviewCause,
    SourceSet, StatementGroup, StatementHistory, StatementIntake, StoreProblem, VerifiedStatement,
    compare_with_history,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobProgress {
    pub finished: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobProblem {
    UnknownJob,
    Store(StoreProblem),
}

pub fn start_job(
    intake: &StatementIntake,
    jobs: &mut impl JobStore,
) -> Result<JobId, StoreProblem> {
    let items: Vec<SourceSet> = intake.groups.iter().map(source_set).collect();
    jobs.start_job(&items)
}

pub fn run_job<S: JobStore + StatementHistory>(
    id: &JobId,
    intake: &StatementIntake,
    missing_posting_dates: MissingPostingDates,
    store: &mut S,
    on_progress: &mut dyn FnMut(JobProgress) -> ControlFlow<()>,
) -> Result<ControlFlow<()>, JobProblem> {
    let job = store
        .job(id)
        .map_err(JobProblem::Store)?
        .ok_or(JobProblem::UnknownJob)?;
    let total = job.items.len();
    for (position, item) in job.items.iter().enumerate() {
        if item.outcome.is_some() {
            continue;
        }
        let group = intake
            .groups
            .iter()
            .find(|group| source_set(group) == item.sources);
        let result = match group {
            Some(group) => process_group(group, missing_posting_dates, store),
            None => Ok(needs_review([ReviewCause::SourcesChanged])),
        };
        result
            .and_then(|result| store.finish_item(id, position, &result))
            .map_err(JobProblem::Store)?;
        let progress = JobProgress {
            finished: position.saturating_add(1),
            total,
        };
        if on_progress(progress).is_break() {
            return Ok(ControlFlow::Break(()));
        }
    }
    Ok(ControlFlow::Continue(()))
}

impl Job {
    #[must_use]
    pub fn covers(&self, intake: &StatementIntake) -> bool {
        let sources: BTreeSet<&SourceSet> = self.items.iter().map(|item| &item.sources).collect();
        intake
            .groups
            .iter()
            .all(|group| sources.contains(&source_set(group)))
    }
}

fn source_set(group: &StatementGroup) -> SourceSet {
    group
        .sources
        .iter()
        .map(|source| source.fingerprint)
        .collect()
}

fn process_group(
    group: &StatementGroup,
    missing_posting_dates: MissingPostingDates,
    history: &impl StatementHistory,
) -> Result<ItemResult, StoreProblem> {
    let causes = match group.plan {
        ExtractionPlan::Csv {
            has_pdf_evidence: true,
        } => match verify_pair(group, missing_posting_dates) {
            Ok(statement) => return record(statement, history),
            Err(causes) => causes,
        },
        ExtractionPlan::Csv {
            has_pdf_evidence: false,
        } => BTreeSet::from([ReviewCause::PdfMissing]),
        ExtractionPlan::PdfOnly => BTreeSet::from([ReviewCause::AiNeeded]),
        ExtractionPlan::Review(reason) => BTreeSet::from([reason.into()]),
    };
    Ok(ItemResult::NeedsReview(causes))
}

fn verify_pair(
    group: &StatementGroup,
    missing_posting_dates: MissingPostingDates,
) -> Result<VerifiedStatement, BTreeSet<ReviewCause>> {
    let mut contents = group.sources.iter().map(|source| &source.content);
    let statement = contents.clone().find_map(|content| content.statement());
    let evidence = contents.find_map(|content| content.evidence());
    let (Some(statement), Some(evidence)) = (statement, evidence) else {
        return Err(BTreeSet::from([ReviewCause::SourceUnreadable]));
    };
    VerifiedStatement::verify(statement, evidence, missing_posting_dates)
        .map_err(|blockers| blockers.into_iter().map(ReviewCause::from).collect())
}

fn record(
    statement: VerifiedStatement,
    history: &impl StatementHistory,
) -> Result<ItemResult, StoreProblem> {
    let key = &statement.contents().key;
    let recorded = history.statements_of(&key.account, key.currency)?;
    Ok(match compare_with_history(&statement, &recorded) {
        HistoryComparison::New => ItemResult::New(statement),
        HistoryComparison::Unchanged => ItemResult::Unchanged(key.clone()),
        HistoryComparison::Corrected(correction) => ItemResult::Corrected(correction),
        HistoryComparison::Conflict(conflict) => needs_review([conflict.into()]),
    })
}

fn needs_review(causes: impl IntoIterator<Item = ReviewCause>) -> ItemResult {
    ItemResult::NeedsReview(causes.into_iter().collect())
}
