#[path = "support/bank_files.rs"]
mod bank_files;
#[path = "support/file_names.rs"]
mod file_names;
#[path = "../../pdf-statements/tests/support/mod.rs"]
mod pdf;

use std::collections::BTreeSet;
use std::thread;
use std::time::{Duration, Instant};

use bank_files::{BankFiles, csv_of, pdf_of};
use file_names::file_names;
use syncengine_application::ExportScope::{Everything, NewAndCorrected};
use syncengine_application::{ItemOutcome, JobId, ReviewCause, start_job};
use syncengine_local_processor::{
    Configuration, JobState, JobStatus, LocalProcessor, LocalWorkspace, ProcessingProblem,
};
use syncengine_workspace_store::{Retention, WorkspaceStore};

const LONGEST_JOB: Duration = Duration::from_secs(20);
const MANY_MONTHS: usize = 60;
const MORE_FILES_THAN_ALLOWED: usize = 10_001;

struct Home {
    files: BankFiles,
    processor: LocalProcessor,
}

impl Home {
    fn new(files: BankFiles, settings: &str) -> Self {
        let configuration = Configuration::parse(&files.settings("home", settings)).unwrap();
        Self {
            files,
            processor: LocalProcessor::open(&configuration).unwrap(),
        }
    }

    fn workspace(&self) -> &LocalWorkspace {
        &self.processor.workspaces()["home"]
    }

    fn wait(&self) -> JobStatus {
        let start = Instant::now();
        loop {
            let status = self.workspace().job(None).unwrap().unwrap();
            if status.state != JobState::Running {
                return status;
            }
            assert!(start.elapsed() < LONGEST_JOB);
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn outcomes(&self) -> Vec<ItemOutcome> {
        let started = self.workspace().process().unwrap();
        let status = self.wait();
        assert_eq!(status.state, JobState::Finished);
        assert_eq!(status.job.id, started.id);
        assert_eq!(status.job.items.len(), started.total);
        let items = status.job.items.into_iter();
        items.map(|item| item.outcome.unwrap()).collect()
    }
}

fn with_months(months: usize) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    for month in 0..months {
        files.add_month("home", month);
    }
    files
}

fn without_posting_dates() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    let csv: String = csv_of(0)
        .lines()
        .map(|line| {
            let columns: Vec<&str> = line.split(',').collect();
            format!("{},{}\n", columns[0], columns[2..].join(","))
        })
        .collect();
    files.write("home", "undated.csv", csv);
    files.write("home", "undated.pdf", pdf_of(0));
    files
}

#[test]
fn a_job_runs_in_the_background_and_its_results_are_exported() {
    let home = Home::new(with_months(2), "");
    assert_eq!(home.workspace().job(None), Ok(None));

    let outcomes = home.outcomes();

    assert!(matches!(
        outcomes[..],
        [ItemOutcome::Recorded(_), ItemOutcome::Recorded(_)]
    ));
    assert_eq!(home.workspace().statements().unwrap().len(), 2);
    assert_eq!(home.workspace().export(NewAndCorrected).unwrap().len(), 2);
    assert_eq!(home.workspace().export(NewAndCorrected), Ok(vec![]));
    assert_eq!(home.workspace().export(Everything).unwrap().len(), 2);
    assert_eq!(file_names(&home.files.folder("home", "outbox")).len(), 2);
}

#[test]
fn the_same_files_again_change_nothing() {
    let home = Home::new(with_months(1), "");
    home.outcomes();

    assert!(matches!(home.outcomes()[..], [ItemOutcome::Unchanged(_)]));
}

#[test]
fn a_second_call_joins_the_running_job() {
    let home = Home::new(with_months(MANY_MONTHS), "");

    let first = home.workspace().process().unwrap();
    let running = home.workspace().job(Some(&first.id)).unwrap().unwrap();
    let second = home.workspace().process().unwrap();

    assert_eq!(running.state, JobState::Running);
    assert!(!first.leaves_out_new_files);
    assert!(!second.leaves_out_new_files);
    assert_eq!((first.total, first.is_continued), (MANY_MONTHS, false));
    assert_eq!((second.total, second.is_continued), (MANY_MONTHS, true));
    assert_eq!(second.id, first.id);
    assert_eq!(home.wait().state, JobState::Finished);
    let third = home.workspace().process().unwrap();
    assert_ne!(third.id, first.id);
    assert!(!third.is_continued);
    home.wait();
}

#[test]
fn a_running_job_says_that_it_leaves_out_new_files() {
    let home = Home::new(with_months(MANY_MONTHS), "");
    let first = home.workspace().process().unwrap();
    home.files.add_month("home", MANY_MONTHS);

    let second = home.workspace().process().unwrap();

    assert_eq!(second.id, first.id);
    assert!(second.leaves_out_new_files);
    home.wait();
    assert_eq!(home.outcomes().len(), MANY_MONTHS + 1);
}

fn interrupted_job(home: &Home) -> JobId {
    let intake = home.workspace().take_in().unwrap();
    let state = home.files.folder("home", "state");
    let mut store = WorkspaceStore::open(&state, Retention::Persistent).unwrap();
    start_job(&intake, &mut store).unwrap()
}

#[test]
fn a_statement_added_after_an_interruption_is_not_left_out() {
    let home = Home::new(with_months(2), "");
    let interrupted = interrupted_job(&home);
    home.files.add_month("home", 2);

    let started = home.workspace().process().unwrap();

    assert_ne!(started.id, interrupted);
    assert_eq!((started.total, started.is_continued), (3, false));
    assert_eq!(home.wait().state, JobState::Finished);
    assert_eq!(home.workspace().statements().unwrap().len(), 3);
}

#[test]
fn an_interrupted_job_continues_with_the_same_id() {
    let home = Home::new(with_months(2), "");
    let interrupted = interrupted_job(&home);
    let before = home.workspace().job(Some(&interrupted)).unwrap().unwrap();
    assert_eq!(before.state, JobState::Interrupted);

    let continued = home.workspace().process().unwrap();

    assert_eq!(continued.id, interrupted);
    assert_eq!((continued.total, continued.is_continued), (2, true));
    assert_eq!(home.wait().state, JobState::Finished);
}

#[test]
fn an_unknown_job_is_not_found() {
    let home = Home::new(with_months(1), "");
    home.outcomes();
    let unknown = JobId::parse(&"0".repeat(32)).unwrap();

    assert_eq!(home.workspace().job(Some(&unknown)), Ok(None));
}

#[test]
fn a_pdf_without_a_csv_waits_for_ai_and_stops_nothing_else() {
    let files = with_months(1);
    files.write("home", "alone.pdf", pdf_of(1));
    let home = Home::new(files, "");

    let outcomes = home.outcomes();

    let waiting = ItemOutcome::NeedsReview(BTreeSet::from([ReviewCause::AiNeeded]));
    assert_eq!(outcomes.len(), 2);
    assert!(outcomes.contains(&waiting));
    assert_eq!(home.workspace().export(NewAndCorrected).unwrap().len(), 1);
}

#[test]
fn a_missing_posting_date_blocks_the_statement_unless_the_owner_decided_otherwise() {
    let blocked = Home::new(without_posting_dates(), "").outcomes();
    let allowed = Home::new(
        without_posting_dates(),
        "missing_posting_dates = \"use_transaction_dates\"",
    )
    .outcomes();

    assert_eq!(
        blocked,
        [ItemOutcome::NeedsReview(BTreeSet::from([
            ReviewCause::PostingDateMissing
        ]))]
    );
    assert!(matches!(allowed[..], [ItemOutcome::Recorded(_)]));
}

#[test]
fn a_stateless_workspace_exports_while_it_runs() {
    let home = Home::new(with_months(1), "retention = \"stateless\"");

    home.outcomes();

    assert_eq!(home.workspace().export(NewAndCorrected).unwrap().len(), 1);
}

#[test]
fn too_many_files_start_no_job() {
    let files = BankFiles::new(&["home"]);
    for file in 0..MORE_FILES_THAN_ALLOWED {
        files.write("home", &file.to_string(), "");
    }
    let home = Home::new(files, "");

    assert_eq!(
        home.workspace().process(),
        Err(ProcessingProblem::TooManyFiles)
    );
    assert_eq!(home.workspace().job(None), Ok(None));
}
