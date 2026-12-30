use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use statementproof_application::{
    AssessmentRules, EvidenceMemory, ItemOutcome, JobStore, MissingPostingDates, ProposalStore,
    ReviewCause, StoreProblem, TransactionProposer, run_job, start_job, take_in_statements,
};
use statementproof_domain::Fingerprint;
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_workspace_store::WorkspaceStore;

use crate::one_file::{FINGERPRINT_OF_THE_PDF, OneFile};
use crate::{MadeUpStatement, Score};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurement {
    pub score: Score,
    pub verdict: Verdict,
    pub time: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Right,
    WrongButPasses,
    Waits(BTreeSet<ReviewCause>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasuringProblem {
    ModelUnavailable,
    ModelRefused,
    NotMeasured,
}

pub fn measure(
    statement: &MadeUpStatement,
    ai: &dyn TransactionProposer,
) -> Result<Measurement, MeasuringProblem> {
    let mut store = WorkspaceStore::in_memory().map_err(|_| MeasuringProblem::NotMeasured)?;
    let started = Instant::now();
    let outcome = process(statement, ai, &mut store)?;
    let time = started.elapsed();
    let causes = match outcome {
        ItemOutcome::NeedsReview(causes) => causes,
        _ => BTreeSet::new(),
    };
    if causes.contains(&ReviewCause::AiUnavailable) {
        return Err(MeasuringProblem::ModelUnavailable);
    }
    if causes.contains(&ReviewCause::AiRefused) {
        return Err(MeasuringProblem::ModelRefused);
    }
    let pdf = Fingerprint::from_sha256(FINGERPRINT_OF_THE_PDF);
    let proposals = store.proposals(&pdf).map_err(not_measured)?;
    let score = Score::of_pages(statement.pages, &proposals);
    let verdict = if score.is_right() && causes.iter().all(|cause| no_model_can_avoid(*cause)) {
        Verdict::Right
    } else if causes.is_empty() {
        Verdict::WrongButPasses
    } else {
        Verdict::Waits(causes)
    };
    Ok(Measurement {
        score,
        verdict,
        time,
    })
}

fn process(
    statement: &MadeUpStatement,
    ai: &dyn TransactionProposer,
    store: &mut WorkspaceStore,
) -> Result<ItemOutcome, MeasuringProblem> {
    let file = OneFile {
        bytes: statement.pdf(),
    };
    let rules = AssessmentRules {
        missing_posting_dates: MissingPostingDates::UseTransactionDates,
        proposals: &PdfStatementReader,
        ai: Some(ai),
    };
    let intake = take_in_statements(&file, &PdfStatementReader, &EvidenceMemory::default())
        .map_err(|_| MeasuringProblem::NotMeasured)?;
    let job = start_job(&intake, store).map_err(not_measured)?;
    run_job(&job, &intake, &rules, store, &mut |_| {
        ControlFlow::Continue(())
    })
    .map(drop)
    .map_err(|_| MeasuringProblem::NotMeasured)?;
    let finished = store.job(&job).map_err(not_measured)?;
    finished
        .and_then(|job| job.items.into_iter().next()?.outcome)
        .ok_or(MeasuringProblem::NotMeasured)
}

fn no_model_can_avoid(cause: ReviewCause) -> bool {
    cause == ReviewCause::DirectionUnproven
}

fn not_measured(_: StoreProblem) -> MeasuringProblem {
    MeasuringProblem::NotMeasured
}
