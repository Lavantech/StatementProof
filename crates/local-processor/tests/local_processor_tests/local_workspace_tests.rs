use std::collections::BTreeSet;
use std::thread;
use std::time::{Duration, Instant};

use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::{
    ConfirmedStatement, DecisionProblem, ExportBlocker, Finding, ItemOutcome, ItemResult, JobId,
    ReviewCause, StoreProblem, start_job,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, ExtractionPlan, MaskedAccount, StatementPeriod,
};
use statementproof_local_processor::{
    Configuration, JobFailure, JobState, JobStatus, LocalProcessor, LocalWorkspace,
    ProcessingProblem,
};
use statementproof_workspace_store::{Retention, WorkspaceStore};

use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::file_names::file_names;
use crate::full_disk::{accept_results, refuse_results};
use crate::synthetic_statement::{csv_of, pdf_of};

const LONGEST_JOB: Duration = Duration::from_secs(20);
const SHORT_WHILE: Duration = Duration::from_millis(100);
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

    fn reopened(self, settings: &str) -> Self {
        Self::new(self.files, settings)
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

fn with_a_pdf_alone() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.pdf", pdf_of(0));
    files
}

fn january(day: i8) -> Date {
    Date::new(2020, 1, day).unwrap()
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

fn with_the_same_ids_in_two_months() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    for month in 0..2 {
        let csv: String = csv_of(month)
            .replace("Transaction Date", "Transaction ID,Transaction Date")
            .replace("\n2020", "\nbank-7,2020")
            .replacen("bank-7", "", 1);
        files.write("home", &format!("{month}.csv"), csv);
        files.write("home", &format!("{month}.pdf"), pdf_of(month));
    }
    files
}

#[test]
fn a_bank_id_of_a_recorded_statement_blocks_the_next_one() {
    let home = Home::new(with_the_same_ids_in_two_months(), "");

    let outcomes = home.outcomes();

    let repeated = ItemOutcome::NeedsReview(BTreeSet::from([ReviewCause::BankIdsRepeat]));
    assert!(matches!(outcomes[0], ItemOutcome::Recorded(_)));
    assert_eq!(outcomes[1..], [repeated]);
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
    let ollama = FakeOllama::start(Mood::Right);
    let home = Home::new(with_a_pdf_alone(), &ollama.settings());
    let unanswered = ollama.hold_answers();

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
    let ollama = FakeOllama::start(Mood::Right);
    let home = Home::new(with_a_pdf_alone(), &ollama.settings());
    let unanswered = ollama.hold_answers();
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
    let ollama = FakeOllama::start(Mood::Right);
    let home = Home::new(with_a_pdf_alone(), &ollama.settings());
    let unanswered = ollama.hold_answers();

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
    let ollama = FakeOllama::start(Mood::Right);
    let home = Home::new(with_a_pdf_alone(), &ollama.settings());
    let unanswered = ollama.hold_answers();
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
fn a_pdf_without_a_csv_waits_for_ai_and_stops_nothing_else() {
    let files = with_months(1);
    files.write("home", "alone.pdf", pdf_of(1));
    let home = Home::new(files, "");

    let outcomes = home.outcomes();

    let waiting = ItemOutcome::NeedsReview(BTreeSet::from([ReviewCause::AiNeeded]));
    assert_eq!(outcomes.len(), 2);
    assert!(outcomes.contains(&waiting));
    assert_eq!(
        home.workspace()
            .export(NewAndCorrected, &BTreeSet::new())
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_decision_is_checked_remembered_and_used_by_the_next_job() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "alone.csv", csv_of(0));
    let home = Home::new(files, "");
    let [item] = &home.workspace().review().unwrap().items[..] else {
        panic!("one statement waits");
    };
    let mut decision = item.next_decision.clone();
    let mut confirm = |closing_cents| {
        decision.statement = ConfirmedStatement {
            account: MaskedAccount::from_printed("1234"),
            period: StatementPeriod::new(january(1), january(28)),
            opening_balance: Some(AmountOwed::from_cents(80_00)),
            closing_balance: Some(AmountOwed::from_cents(closing_cents)),
            balance_date: Some(january(28)),
            currency: None,
            confirmations: BTreeSet::new(),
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
    assert_eq!(
        blocked.assessment.blockers,
        [ExportBlocker::Disagreement(Finding::BalanceChangeDiffers)]
    );
    assert_eq!(confirm(699_75), Ok(()));

    let restarted = home.reopened("");
    assert!(matches!(
        restarted.outcomes()[..],
        [ItemOutcome::Recorded(_)]
    ));
    assert_eq!(
        restarted
            .workspace()
            .export(NewAndCorrected, &BTreeSet::new())
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_csv_recorded_for_a_mistyped_account_is_not_recorded_again_with_its_pdf() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.csv", csv_of(0));
    let home = Home::new(files, "");
    let mut decision = home.workspace().review().unwrap().items[0]
        .next_decision
        .clone();
    decision.statement = ConfirmedStatement {
        account: MaskedAccount::from_printed("4321"),
        period: StatementPeriod::new(january(1), january(28)),
        opening_balance: Some(AmountOwed::from_cents(80_00)),
        closing_balance: Some(AmountOwed::from_cents(699_75)),
        balance_date: Some(january(28)),
        ..ConfirmedStatement::default()
    };
    assert_eq!(home.workspace().decide(&decision), Ok(()));
    assert!(matches!(home.outcomes()[..], [ItemOutcome::Recorded(_)]));

    home.files.write("home", "january.pdf", pdf_of(0));

    let another =
        ItemOutcome::NeedsReview(BTreeSet::from([ReviewCause::RecordedForAnotherAccount]));
    assert_eq!(home.outcomes(), [another]);
    assert_eq!(home.workspace().statements().unwrap().len(), 1);
}

#[test]
fn a_csv_row_without_a_pdf_is_reported_as_left_out() {
    let files = with_months(1);
    let two_months = csv_of(0) + csv_of(1).split_once('\n').unwrap().1;
    files.write("home", "synthetic-card-1234-0.csv", two_months);
    let home = Home::new(files, "");

    let left_out = home.workspace().left_out().unwrap();

    let counts: Vec<usize> = left_out.rows.iter().map(|rows| rows.count).collect();
    assert_eq!((counts, left_out.refused.len()), (vec![2], 0));
}

#[test]
fn an_answer_about_a_csv_is_used_when_the_files_are_read_again() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "alone.csv", csv_of(0).replace(" (CAD)", ""));
    let home = Home::new(files, "");
    let mut decision = home.workspace().review().unwrap().items[0]
        .next_decision
        .clone();
    decision.csv.currency = Some(Currency::Usd);

    assert_eq!(home.workspace().decide(&decision), Ok(()));

    assert_eq!(
        home.workspace().take_in().unwrap().groups[0].plan,
        ExtractionPlan::Csv {
            has_pdf_evidence: false
        }
    );
    assert_eq!(
        home.workspace().decide(&decision),
        Err(DecisionProblem::Outdated)
    );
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
