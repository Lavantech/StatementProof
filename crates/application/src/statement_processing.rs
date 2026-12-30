use std::collections::BTreeSet;
use std::ops::ControlFlow;

use statementproof_domain::Fingerprint;

use crate::ai_reading::read_missing_pages;
use crate::assessment::needs_review;
use crate::statement_review::name_problem;
use crate::{
    AiProblem, AssessmentRules, ItemResult, Job, JobId, JobStore, OwnerDecisions, ReviewCause,
    StatementIntake, StatementPdf, StatementRecords, StoreProblem, assess_pdf,
};

const MOST_LOOKS_AT_A_STATEMENT: usize = 5;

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
    let pdfs: Vec<Fingerprint> = intake
        .statements
        .iter()
        .map(|statement| statement.fingerprint)
        .collect();
    jobs.start_job(&pdfs)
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
        let mut process = |store: &mut S| match intake.statement(&item.pdf) {
            Some(statement) => process_pdf(statement, &decisions, rules, store, &mut outage),
            None => Ok(needs_review([ReviewCause::PdfChanged])),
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
        let pdfs: BTreeSet<&Fingerprint> = self.items.iter().map(|item| &item.pdf).collect();
        intake
            .statements
            .iter()
            .all(|statement| pdfs.contains(&statement.fingerprint))
    }
}

fn finish_item<S: JobStore>(
    id: &JobId,
    position: usize,
    process: &mut dyn FnMut(&mut S) -> Result<ItemResult, StoreProblem>,
    store: &mut S,
) -> Result<(), StoreProblem> {
    for _ in 0..MOST_LOOKS_AT_A_STATEMENT {
        let result = process(store)?;
        match store.finish_item(id, position, &result) {
            Err(StoreProblem::ChangedMeanwhile) if is_finished(id, position, store)? => {
                return Ok(());
            }
            Err(StoreProblem::ChangedMeanwhile) => {}
            finished => return finished,
        }
    }
    Err(StoreProblem::ChangedMeanwhile)
}

fn is_finished(id: &JobId, position: usize, jobs: &impl JobStore) -> Result<bool, StoreProblem> {
    let job = jobs.job(id)?;
    let item = job.as_ref().and_then(|job| job.items.get(position));
    Ok(item.is_some_and(|item| item.outcome.is_some()))
}

fn process_pdf(
    pdf: &StatementPdf,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    store: &mut impl StatementRecords,
    outage: &mut Option<AiProblem>,
) -> Result<ItemResult, StoreProblem> {
    let mut result = assess_pdf(pdf, decisions, rules, store)?.result;
    let (Some(ai), Ok(evidence), ItemResult::NeedsReview(causes)) =
        (rules.ai, &pdf.evidence, &mut result)
    else {
        return Ok(result);
    };
    if !causes.contains(&ReviewCause::AiReadingUnfinished) {
        return Ok(result);
    }
    let problem = match *outage {
        Some(problem) => problem,
        None => match read_missing_pages(&pdf.fingerprint, &evidence.text.pages, ai, store)? {
            Ok(()) => return Ok(assess_pdf(pdf, decisions, rules, store)?.result),
            Err(problem) => problem,
        },
    };
    *outage = problem.is_the_same_for_every_file().then_some(problem);
    name_problem(causes, problem.into());
    Ok(result)
}
