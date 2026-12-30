use std::collections::BTreeSet;
use std::thread;
use std::time::{Duration, Instant};

use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::{
    ConfirmedStatement, DecisionProblem, Finding, ItemOutcome, ItemResult, JobId, ReviewCause,
    StoreProblem, start_job,
};
use statementproof_domain::{AmountOwed, MaskedAccount};
use statementproof_local_processor::{
    Configuration, JobFailure, JobState, JobStatus, LocalProcessor, LocalWorkspace,
    ProcessingProblem,
};
use statementproof_pdf_drawing::draw_pages;
use statementproof_workspace_store::{Retention, WorkspaceStore};

use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::file_names::file_names;
use crate::full_disk::{accept_results, refuse_results};
use crate::synthetic_statement::text_of;

const LONGEST_JOB: Duration = Duration::from_secs(20);
const SHORT_WHILE: Duration = Duration::from_millis(100);
const MORE_FILES_THAN_ALLOWED: usize = 10_001;

struct Home {
    files: BankFiles,
    ollama: FakeOllama,
    processor: LocalProcessor,
}

impl Home {
    fn new(files: BankFiles, settings: &str) -> Self {
        Self::open(files, FakeOllama::start(Mood::Right), settings)
    }

    fn open(files: BankFiles, ollama: FakeOllama, settings: &str) -> Self {
        let settings = format!("{settings}\n{}", ollama.settings());
        let configuration = Configuration::parse(&files.settings("home", &settings)).unwrap();
        Self {
            files,
            ollama,
            processor: LocalProcessor::open(&configuration).unwrap(),
        }
    }

    fn reopened(self) -> Self {
        Self::open(self.files, self.ollama, "")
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

fn with_january(text: &str) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.pdf", draw_pages(&[text]));
    files
}

fn without_posting_dates() -> BankFiles {
    with_january(
        &text_of(0)
            .replace("Post date|", "")
            .replace("Jan 4|", "")
            .replace("Jan 16|", ""),
    )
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
    assert_eq!(
        home.workspace()
            .export(NewAndCorrected, &BTreeSet::new())
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        home.workspace().export(NewAndCorrected, &BTreeSet::new()),
        Ok(vec![])
    );
    assert_eq!(
        home.workspace()
            .export(Everything, &BTreeSet::new())
            .unwrap()
            .len(),
        2
    );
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
    let home = Home::new(with_months(1), "");
    let unanswered = home.ollama.hold_answers();

    let first = home.workspace().process().unwrap();
    let running = home.workspace().job(Some(&first.id)).unwrap().unwrap();
    let second = home.workspace().process().unwrap();
    drop(unanswered);

    assert_eq!(running.state, JobState::Running);
    assert!(!first.leaves_out_new_files);
    assert!(!second.leaves_out_new_files);
    assert_eq!((first.total, first.is_continued), (1, false));
    assert_eq!((second.total, second.is_continued), (1, true));
    assert_eq!(second.id, first.id);
    assert_eq!(home.wait().state, JobState::Finished);
    let third = home.workspace().process().unwrap();
    assert_ne!(third.id, first.id);
    assert!(!third.is_continued);
    home.wait();
}

#[test]
fn a_running_job_says_that_it_leaves_out_new_files() {
    let home = Home::new(with_months(1), "");
    let unanswered = home.ollama.hold_answers();
    let first = home.workspace().process().unwrap();
    home.files.add_month("home", 1);

    let second = home.workspace().process().unwrap();
    drop(unanswered);

    assert_eq!(second.id, first.id);
    assert!(second.leaves_out_new_files);
    home.wait();
    assert_eq!(home.outcomes().len(), 2);
}

#[test]
fn a_wait_ends_at_its_limit_and_the_next_one_goes_on_with_the_same_job() {
    let home = Home::new(with_months(1), "");
    let unanswered = home.ollama.hold_answers();

    let first = home.workspace().resume_within(Duration::ZERO).unwrap();
    drop(unanswered);
    let second = home.workspace().resume_within(LONGEST_JOB).unwrap();
    let third = home.workspace().resume_within(LONGEST_JOB).unwrap();

    assert_eq!(first.state, JobState::Running);
    assert_eq!(second.state, JobState::Finished);
    assert_eq!(second.job.id, first.job.id);
    assert_eq!(third.state, JobState::Finished);
    assert_ne!(third.job.id, first.job.id);
}

#[test]
fn a_wait_that_joins_a_running_job_also_processes_what_came_later() {
    let home = Home::new(with_months(1), "");
    let unanswered = home.ollama.hold_answers();
    let first = home.workspace().process().unwrap();
    home.files.add_month("home", 1);

    let status = thread::scope(|scope| {
        let wait = scope.spawn(|| home.workspace().process_within(LONGEST_JOB).unwrap());
        thread::sleep(SHORT_WHILE);
        drop(unanswered);
        wait.join().unwrap()
    });

    assert_ne!(status.job.id, first.id);
    assert_eq!(status.state, JobState::Finished);
    assert_eq!(status.job.items.len(), 2);
}

#[test]
fn a_finished_job_nobody_waited_for_is_only_used_for_the_same_files() {
    let home = Home::new(with_months(1), "");
    let first = home.workspace().process().unwrap();
    home.wait();
    let same_files = home.workspace().resume_within(LONGEST_JOB).unwrap();
    let another = home.workspace().process().unwrap();
    home.wait();
    home.files.add_month("home", 1);

    let more_files = home.workspace().resume_within(LONGEST_JOB).unwrap();

    assert_eq!(same_files.job.id, first.id);
    assert_ne!(more_files.job.id, another.id);
    assert_eq!(more_files.job.items.len(), 2);
}

#[test]
fn a_job_that_stopped_early_is_not_waited_for_again() {
    let home = Home::new(with_months(2), "");
    refuse_results(&home.files, "home");

    let stopped = home.workspace().resume_within(LONGEST_JOB).unwrap();
    accept_results(&home.files, "home");
    let continued = home.workspace().resume_within(LONGEST_JOB).unwrap();

    assert_eq!(stopped.state, JobState::Interrupted);
    let failure = JobFailure::Store(StoreProblem::Unavailable);
    assert_eq!(stopped.stopped_by, Some(failure));
    assert_eq!(continued.job.id, stopped.job.id);
    assert_eq!(continued.state, JobState::Finished);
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
    assert_eq!(before.stopped_by, None);

    let continued = home.workspace().process().unwrap();

    assert_eq!(continued.id, interrupted);
    assert_eq!((continued.total, continued.is_continued), (2, true));
    assert_eq!(home.wait().state, JobState::Finished);
}

#[test]
fn a_job_that_cannot_save_its_results_says_why_and_can_go_on() {
    let home = Home::new(with_months(2), "");
    refuse_results(&home.files, "home");
    let started = home.workspace().process().unwrap();

    let stopped = home.wait();

    assert_eq!(stopped.state, JobState::Interrupted);
    let failure = JobFailure::Store(StoreProblem::Unavailable);
    assert_eq!(stopped.stopped_by, Some(failure));
    accept_results(&home.files, "home");
    let continued = home.workspace().process().unwrap();
    assert_eq!((continued.id, continued.is_continued), (started.id, true));
    let finished = home.wait();
    assert_eq!(finished.state, JobState::Finished);
    assert_eq!(finished.stopped_by, None);
}

#[test]
fn an_unknown_job_is_not_found() {
    let home = Home::new(with_months(1), "");
    home.outcomes();
    let unknown = JobId::parse(&"0".repeat(32)).unwrap();

    assert_eq!(home.workspace().job(Some(&unknown)), Ok(None));
}

#[test]
fn a_pdf_that_cannot_be_read_stops_nothing_else() {
    let files = with_months(1);
    files.write("home", "damaged.pdf", "no PDF");
    let home = Home::new(files, "");

    let outcomes = home.outcomes();

    let unreadable = ItemOutcome::NeedsReview(BTreeSet::from([ReviewCause::PdfUnreadable]));
    assert_eq!(outcomes.len(), 2);
    assert!(outcomes.contains(&unreadable));
    let exports = home.workspace().export(NewAndCorrected, &BTreeSet::new());
    assert_eq!(exports.unwrap().len(), 1);
}

#[test]
fn a_decision_is_checked_remembered_and_used_by_the_next_job() {
    let text = text_of(0)
        .replace("Account number: **** **** **** 1234\n", "")
        .replace("Previous balance|New balance|", "")
        .replace("$80.00|$699.75|", "");
    let home = Home::new(with_january(&text), "");
    home.outcomes();
    let [item] = &home.workspace().review().unwrap().items[..] else {
        panic!("one statement waits");
    };
    let mut decision = item.next_decision.clone();
    let mut confirm = |closing_cents| {
        decision.statement = ConfirmedStatement {
            account: MaskedAccount::from_printed("1234"),
            opening_balance: Some(AmountOwed::from_cents(80_00)),
            closing_balance: Some(AmountOwed::from_cents(closing_cents)),
            ..ConfirmedStatement::default()
        };
        home.workspace().decide(&decision)
    };

    let Err(DecisionProblem::StillBlocked(blocked)) = confirm(699_76) else {
        panic!("a balance that is one cent off was accepted");
    };
    assert_eq!(
        blocked.assessment.result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::BalanceChangeDiffers]))
    );
    assert_eq!(blocked.assessment.findings, [Finding::BalanceChangeDiffers]);
    assert_eq!(confirm(699_75), Ok(()));
    assert_eq!(confirm(699_75), Err(DecisionProblem::Outdated));

    let restarted = home.reopened();
    assert!(matches!(
        restarted.outcomes()[..],
        [ItemOutcome::Recorded(_)]
    ));
    assert_eq!(restarted.ollama.questions_asked(), 1);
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

    assert_eq!(
        home.workspace()
            .export(NewAndCorrected, &BTreeSet::new())
            .unwrap()
            .len(),
        1
    );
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
