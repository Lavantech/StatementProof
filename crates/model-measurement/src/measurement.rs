use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use statementproof_application::{
    AiReaders, AssessmentRules, ColumnMatchStore, EvidenceMemory, ItemOutcome, JobStore,
    MissingPostingDates, ProposalStore, ReviewCause, StatementReaders, StoreProblem, run_job,
    start_job, take_in_statements,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::Fingerprint;
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_workspace_store::WorkspaceStore;

use crate::one_file::{FINGERPRINT_OF_THE_FILE, OneFile};
use crate::{Contents, MadeUpStatement, Score};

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
    ai: AiReaders<'_>,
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
    let score = score(statement, &store).map_err(not_measured)?;
    let verdict = match statement.contents {
        Contents::Csv { .. } if score.is_right() => Verdict::Right,
        Contents::Pdf(_) if causes.is_empty() && score.is_right() => Verdict::Right,
        Contents::Pdf(_) if causes.is_empty() => Verdict::WrongButPasses,
        _ => Verdict::Waits(causes),
    };
    Ok(Measurement {
        score,
        verdict,
        time,
    })
}

fn process(
    statement: &MadeUpStatement,
    ai: AiReaders<'_>,
    store: &mut WorkspaceStore,
) -> Result<ItemOutcome, MeasuringProblem> {
    let file = OneFile {
        bytes: statement.file(),
    };
    let readers = StatementReaders {
        detectors: &[&CsvStatementReader, &PdfStatementReader],
        csv: &CsvStatementReader,
        pdf: &PdfStatementReader,
        already_read: &EvidenceMemory::default(),
    };
    let rules = AssessmentRules {
        missing_posting_dates: MissingPostingDates::UseTransactionDates,
        proposals: &PdfStatementReader,
        ai: Some(ai),
    };
    let intake = take_in_statements(&file, &readers, &BTreeMap::new())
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

fn score(statement: &MadeUpStatement, store: &WorkspaceStore) -> Result<Score, StoreProblem> {
    match statement.contents {
        Contents::Pdf(pages) => {
            let pdf = Fingerprint::from_sha256(FINGERPRINT_OF_THE_FILE);
            Ok(Score::of_pages(pages, &store.proposals(&pdf)?))
        }
        Contents::Csv { columns, .. } => {
            let names: Vec<String> = columns.iter().map(|(name, _)| (*name).to_owned()).collect();
            let proposed = store.proposed_match(&names)?.unwrap_or_default();
            let known = columns.iter().map(|(_, field)| *field);
            Ok(Score::of_columns(known, &proposed))
        }
    }
}

fn not_measured(_: StoreProblem) -> MeasuringProblem {
    MeasuringProblem::NotMeasured
}
