use std::collections::BTreeSet;
use std::ops::ControlFlow;

use crate::ai_reading::read_with_ai;
use crate::assessment::needs_review;
use crate::statement_review::name_problem;
use crate::{
    AiProblem, AssessmentRules, ItemResult, Job, JobId, JobStore, OwnerDecisions, ReviewCause,
    SourceSet, StatementGroup, StatementIntake, StatementRecords, StoreProblem, assess_group,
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

pub fn run_job<S: JobStore + StatementRecords>(
    id: &JobId,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &mut S,
    on_progress: &mut dyn FnMut(JobProgress) -> ControlFlow<()>,
) -> Result<ControlFlow<()>, JobProblem> {
    let job = store
        .job(id)
        .map_err(JobProblem::Store)?
        .ok_or(JobProblem::UnknownJob)?;
    let decisions = store.decisions().map_err(JobProblem::Store)?;
    let total = job.items.len();
    let mut outage = None;
    for (position, item) in job.items.iter().enumerate() {
        if item.outcome.is_some() {
            continue;
        }
        let group = intake
            .groups
            .iter()
            .find(|group| group.source_set() == item.sources);
        let mut process = |store: &mut S| match group {
            Some(group) => process_group(group, &decisions, rules, store, &mut outage),
            None => Ok(needs_review([ReviewCause::SourcesChanged])),
        };
        finish_item(id, position, &mut process, store).map_err(JobProblem::Store)?;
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

fn finish_item<S: JobStore>(
    id: &JobId,
    position: usize,
    process: &mut dyn FnMut(&mut S) -> Result<ItemResult, StoreProblem>,
    store: &mut S,
) -> Result<(), StoreProblem> {
    let result = process(store)?;
    match store.finish_item(id, position, &result) {
        Err(StoreProblem::ChangedMeanwhile) if is_finished(id, position, store)? => Ok(()),
        Err(StoreProblem::ChangedMeanwhile) => {
            let result = process(store)?;
            store.finish_item(id, position, &result)
        }
        finished => finished,
    }
}

fn is_finished(id: &JobId, position: usize, jobs: &impl JobStore) -> Result<bool, StoreProblem> {
    let job = jobs.job(id)?;
    let item = job.as_ref().and_then(|job| job.items.get(position));
    Ok(item.is_some_and(|item| item.outcome.is_some()))
}

fn process_group(
    group: &StatementGroup,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    store: &mut impl StatementRecords,
    outage: &mut Option<AiProblem>,
) -> Result<ItemResult, StoreProblem> {
    let mut result = assess_group(group, decisions, rules, store)?.result;
    let (Some(ai), ItemResult::NeedsReview(causes)) = (rules.ai, &mut result) else {
        return Ok(result);
    };
    if !causes.contains(&ReviewCause::AiReadingUnfinished) {
        return Ok(result);
    }
    let problem = match *outage {
        Some(problem) => problem,
        None => match read_with_ai(group, ai, store)? {
            Ok(()) => return Ok(assess_group(group, decisions, rules, store)?.result),
            Err(problem) => problem,
        },
    };
    *outage = problem.is_the_same_for_every_file().then_some(problem);
    name_problem(causes, problem.into());
    Ok(result)
}
