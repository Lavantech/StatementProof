use std::collections::BTreeSet;
use std::thread;
use std::time::{Duration, Instant};

use statementproof_application::{ItemOutcome, ReviewCause};
use statementproof_domain::Fingerprint;
use statementproof_local_processor::{
    AnotherReading, Configuration, JobState, LocalProcessor, LocalWorkspace,
};

use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::synthetic_statement::pdf_of;

const LONGEST_JOB: Duration = Duration::from_secs(20);

fn with_january() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files
}

fn open(files: &BankFiles, settings: &str) -> LocalProcessor {
    let configuration = Configuration::parse(&files.settings("home", settings)).unwrap();
    LocalProcessor::open(&configuration).unwrap()
}

fn wait(workspace: &LocalWorkspace) -> Vec<ItemOutcome> {
    let start = Instant::now();
    loop {
        let status = workspace.job(None).unwrap().unwrap();
        if status.state == JobState::Finished {
            let items = status.job.items.into_iter();
            return items.map(|item| item.outcome.unwrap()).collect();
        }
        assert!(start.elapsed() < LONGEST_JOB);
        thread::sleep(Duration::from_millis(5));
    }
}

fn process(processor: &LocalProcessor) -> Vec<ItemOutcome> {
    let workspace = &processor.workspaces()["home"];
    workspace.process().unwrap();
    wait(workspace)
}

fn read_again(processor: &LocalProcessor) -> Vec<ItemOutcome> {
    let workspace = &processor.workspaces()["home"];
    let january = pdfs(workspace)[0];
    let reading = workspace.read_again(&january, LONGEST_JOB).unwrap();
    assert!(matches!(reading, AnotherReading::Started(_)));
    wait(workspace)
}

fn pdfs(workspace: &LocalWorkspace) -> Vec<Fingerprint> {
    let statements = workspace.take_in().unwrap().statements.into_iter();
    statements.map(|statement| statement.fingerprint).collect()
}

fn review<const N: usize>(causes: [ReviewCause; N]) -> Vec<ItemOutcome> {
    vec![ItemOutcome::NeedsReview(BTreeSet::from(causes))]
}

#[test]
fn a_statement_is_read_by_the_chosen_model_and_recorded() {
    let files = with_january();
    let ollama = FakeOllama::start(Mood::Right);
    let processor = open(&files, &ollama.settings());

    let outcomes = process(&processor);

    assert!(matches!(outcomes[..], [ItemOutcome::Recorded(_)]));
    assert_eq!(ollama.questions_asked(), 1);
    let statements = processor.workspaces()["home"].statements().unwrap();
    let statement = statements[0].details.as_ref().unwrap();
    let transactions = &statement.contents().transactions;
    let read: Vec<(&str, i64)> = transactions
        .iter()
        .map(|transaction| (transaction.description.as_str(), transaction.amount.cents()))
        .collect();
    assert_eq!(
        read,
        [("SYNTHETIC CAFE", -4_25), ("SYNTHETIC SHOP", -615_50)]
    );
}

#[test]
fn an_outage_is_over_when_the_statements_are_processed_again() {
    let files = with_january();
    let ollama = FakeOllama::start(Mood::Busy);
    let processor = open(&files, &ollama.settings());

    assert_eq!(process(&processor), review([ReviewCause::AiUnavailable]));

    ollama.set(Mood::Right);
    assert!(matches!(
        process(&processor)[..],
        [ItemOutcome::Recorded(_)]
    ));
}

#[test]
fn a_wrong_reading_is_kept_until_the_owner_asks_for_another() {
    let files = with_january();
    let ollama = FakeOllama::start(Mood::LeavesOneOut);
    let processor = open(&files, &ollama.settings());
    let left_out = review([
        ReviewCause::PdfEntryNotReadByAi,
        ReviewCause::BalanceChangeDiffers,
    ]);
    assert_eq!(process(&processor), left_out);
    ollama.set(Mood::Right);
    assert_eq!(process(&processor), left_out);
    assert_eq!(ollama.questions_asked(), 1);

    assert!(matches!(
        read_again(&processor)[..],
        [ItemOutcome::Recorded(_)]
    ));

    assert_eq!(ollama.questions_asked(), 2);
    assert!(matches!(
        read_again(&processor)[..],
        [ItemOutcome::Unchanged(_)]
    ));
    assert_eq!(ollama.questions_asked(), 2);
}

#[test]
fn a_pdf_is_read_again_three_times_at_most() {
    let files = with_january();
    files.add_month("home", 1);
    let ollama = FakeOllama::start(Mood::LeavesOneOut);
    let processor = open(&files, &ollama.settings());
    process(&processor);
    for _ in 0..3 {
        read_again(&processor);
    }
    let workspace = &processor.workspaces()["home"];
    let pdfs = pdfs(workspace);

    let refused = workspace.read_again(&pdfs[0], LONGEST_JOB);

    assert_eq!(refused, Ok(AnotherReading::TooMany));
    assert_eq!(ollama.questions_asked(), 5);
    let started = workspace.read_again(&pdfs[1], LONGEST_JOB).unwrap();
    assert!(matches!(started, AnotherReading::Started(_)));
    wait(workspace);
}

#[test]
fn only_a_reading_that_was_thrown_away_counts_as_another_one() {
    let files = with_january();
    let ollama = FakeOllama::start(Mood::Invents);
    let processor = open(&files, &ollama.settings());
    process(&processor);
    for _ in 0..4 {
        read_again(&processor);
    }
    ollama.set(Mood::LeavesOneOut);
    process(&processor);
    let workspace = &processor.workspaces()["home"];
    files.write("home", "later.pdf", pdf_of(1));
    let unanswered = ollama.hold_answers();
    workspace.process().unwrap();
    for _ in 0..4 {
        let busy = workspace.read_again(&pdfs(workspace)[0], Duration::ZERO);
        assert_eq!(busy, Ok(AnotherReading::StillBusy));
    }
    drop(unanswered);
    wait(workspace);
    ollama.set(Mood::Right);

    assert!(matches!(
        read_again(&processor)[0],
        ItemOutcome::Recorded(_)
    ));
}

#[test]
fn an_invented_amount_is_never_kept() {
    let files = with_january();
    let ollama = FakeOllama::start(Mood::Invents);
    let processor = open(&files, &ollama.settings());

    assert_eq!(process(&processor), review([ReviewCause::AiAnswerUnusable]));

    assert_eq!(ollama.questions_asked(), 2);
    assert_eq!(processor.workspaces()["home"].statements().unwrap(), []);
}

#[test]
fn a_reading_survives_a_restart_and_is_kept_when_ai_is_turned_off() {
    let files = with_january();
    let ollama = FakeOllama::start(Mood::LeavesOneOut);
    let reading = process(&open(&files, &ollama.settings()));

    let without_ai = open(&files, "");

    assert!(!without_ai.workspaces()["home"].uses_ai());
    assert_eq!(read_again(&without_ai), reading);
    assert_eq!(ollama.questions_asked(), 1);
}

#[test]
fn a_workspace_without_ai_never_reaches_the_model_of_another() {
    let files = BankFiles::new(&["home", "business"]);
    files.add_month("home", 0);
    let ollama = FakeOllama::start(Mood::Right);
    let settings = format!(
        "{}{}",
        files.settings("home", ""),
        files.settings("business", &ollama.settings())
    );
    let processor = LocalProcessor::open(&Configuration::parse(&settings).unwrap()).unwrap();

    assert_eq!(process(&processor), review([ReviewCause::AiNeeded]));

    assert!(processor.workspaces()["business"].uses_ai());
    assert_eq!(ollama.questions_asked(), 0);
}

#[test]
fn debug_output_only_says_whether_ai_is_chosen() {
    let files = with_january();
    let ollama = FakeOllama::start(Mood::Right);
    for (settings, is_chosen) in [(ollama.settings(), true), (String::new(), false)] {
        let processor = open(&files, &settings);

        let shown = format!("{:?}", processor.workspaces()["home"]);

        assert!(shown.contains(&format!("WorkspaceAi {{ is_chosen: {is_chosen} }}")));
    }
}
