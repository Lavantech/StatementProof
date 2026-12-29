use std::collections::BTreeSet;
use std::ops::ControlFlow;

use crate::{
    DecisionStore, ItemResult, Job, JobId, JobStore, MissingPostingDates, ReviewCause, SourceSet,
    StatementGroup, StatementHistory, StatementIntake, StoreProblem, assess_group,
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
    let items: Vec<SourceSet> = intake
        .groups
        .iter()
        .map(StatementGroup::source_set)
        .collect();
    jobs.start_job(&items)
}

pub fn run_job<S: JobStore + StatementHistory + DecisionStore>(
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
    let decisions = store.decisions().map_err(JobProblem::Store)?;
    let total = job.items.len();
    for (position, item) in job.items.iter().enumerate() {
        if item.outcome.is_some() {
            continue;
        }
        let group = intake
            .groups
            .iter()
            .find(|group| group.source_set() == item.sources);
        let result = match group {
            Some(group) => assess_group(
                group,
                &decisions.statement_facts(&item.sources),
                missing_posting_dates,
                store,
            )
            .map(|assessment| assessment.result),
            None => Ok(ItemResult::NeedsReview(BTreeSet::from([
                ReviewCause::SourcesChanged,
            ]))),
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
            .all(|group| sources.contains(&group.source_set()))
    }
}

impl StatementGroup {
    #[must_use]
    pub fn source_set(&self) -> SourceSet {
        self.sources
            .iter()
            .map(|source| source.fingerprint)
            .collect()
    }
}
