use std::collections::BTreeSet;
use std::ops::ControlFlow;

use crate::ai_reading::read_with_ai;
use crate::assessment::needs_review;
use crate::statement_review::name_problem;
use crate::{
    AiProblem, AssessmentRules, ConfirmedStatement, ItemResult, Job, JobId, JobStore, ReviewCause,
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
        let result = match group {
            Some(group) => {
                let confirmed = decisions.statement_facts(&item.sources);
                process_group(group, &confirmed, rules, store, &mut outage)
            }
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
            .all(|group| sources.contains(&group.source_set()))
    }
}

fn process_group(
    group: &StatementGroup,
    confirmed: &ConfirmedStatement,
    rules: &AssessmentRules<'_>,
    store: &mut impl StatementRecords,
    outage: &mut Option<AiProblem>,
) -> Result<ItemResult, StoreProblem> {
    let mut result = assess_group(group, confirmed, rules, store)?.result;
    let (Some(ai), ItemResult::NeedsReview(causes)) = (rules.ai, &mut result) else {
        return Ok(result);
    };
    if !causes.contains(&ReviewCause::AiReadingUnfinished) {
        return Ok(result);
    }
    let problem = match *outage {
        Some(problem) => problem,
        None => match read_with_ai(group, ai, store)? {
            Ok(()) => return Ok(assess_group(group, confirmed, rules, store)?.result),
            Err(problem) => problem,
        },
    };
    *outage = (problem != AiProblem::AnswerUnusable).then_some(problem);
    name_problem(causes, problem.into());
    Ok(result)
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
