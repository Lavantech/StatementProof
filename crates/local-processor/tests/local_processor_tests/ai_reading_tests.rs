use std::collections::BTreeSet;
use std::thread;
use std::time::{Duration, Instant};

use statementproof_application::StatementField::{
    Credit, Debit, Description, PostingDate, TransactionDate,
};
use statementproof_application::{
    ConfirmedColumns, ItemOutcome, MatchedColumn, OwnerDecision, ReviewCause, ReviewItem, SourceSet,
};
use statementproof_local_processor::{
    AnotherReading, Configuration, JobState, LocalProcessor, LocalWorkspace,
};

use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood, with_unknown_names};
use crate::synthetic_statement::{csv_of, pdf_of};

const LONGEST_JOB: Duration = Duration::from_secs(20);

fn with_pdf() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "alone.pdf", pdf_of(0));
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
    let sources = sources(workspace);
    let reading = workspace.read_again(&sources, LONGEST_JOB).unwrap();
    assert!(matches!(reading, AnotherReading::Started(_)));
    wait(workspace)
}

fn sources(workspace: &LocalWorkspace) -> SourceSet {
    workspace.take_in().unwrap().groups[0].source_set()
}

fn review<const N: usize>(causes: [ReviewCause; N]) -> Vec<ItemOutcome> {
    vec![ItemOutcome::NeedsReview(BTreeSet::from(causes))]
}

#[test]
fn a_pdf_alone_is_read_by_the_chosen_model_and_recorded() {
    let files = with_pdf();
    files.add_month("home", 1);
    let ollama = FakeOllama::start(Mood::Right);
    let processor = open(&files, &ollama.settings());

    let outcomes = process(&processor);

    assert!(matches!(
        outcomes[..],
        [ItemOutcome::Recorded(_), ItemOutcome::Recorded(_)]
    ));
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
    let files = with_pdf();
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
    let files = with_pdf();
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
    let files = with_pdf();
    files.add_month("home", 1);
    let ollama = FakeOllama::start(Mood::LeavesOneOut);
    let processor = open(&files, &ollama.settings());
    process(&processor);
    for _ in 0..3 {
        read_again(&processor);
    }
    let workspace = &processor.workspaces()["home"];

    let refused = workspace.read_again(&sources(workspace), LONGEST_JOB);

    assert_eq!(refused, Ok(AnotherReading::TooMany));
    assert_eq!(ollama.questions_asked(), 4);
    let other = workspace.take_in().unwrap().groups[1].source_set();
    let started = workspace.read_again(&other, LONGEST_JOB).unwrap();
    assert!(matches!(started, AnotherReading::Started(_)));
    wait(workspace);
}

#[test]
fn only_a_reading_that_was_thrown_away_counts_as_another_one() {
    let files = with_pdf();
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
        let busy = workspace.read_again(&sources(workspace), Duration::ZERO);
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
    let files = with_pdf();
    let ollama = FakeOllama::start(Mood::Invents);
    let processor = open(&files, &ollama.settings());

    assert_eq!(process(&processor), review([ReviewCause::AiAnswerUnusable]));

    assert_eq!(ollama.questions_asked(), 2);
    assert_eq!(processor.workspaces()["home"].statements().unwrap(), []);
}

#[test]
fn a_reading_survives_a_restart_and_is_kept_when_ai_is_turned_off() {
    let files = with_pdf();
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
    files.write("home", "alone.pdf", pdf_of(0));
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

fn only_item(workspace: &LocalWorkspace) -> ReviewItem {
    let mut items = workspace.review().unwrap().items;
    assert_eq!(items.len(), 1);
    items.remove(0)
}

fn confirm_suggestion(item: &ReviewItem) -> OwnerDecision {
    let names = item.group.unknown_columns().unwrap().names();
    let columns = names
        .into_iter()
        .zip(item.assessment.suggested_columns.clone())
        .map(|(name, field)| MatchedColumn { name, field });
    let mut decision = item.next_decision.clone();
    decision.csv.columns = Some(ConfirmedColumns::Matched(columns.collect()));
    decision
}

#[test]
fn a_match_the_model_proposed_is_kept_until_the_owner_confirms_it() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "unknown.csv", with_unknown_names(&csv_of(0)));
    let ollama = FakeOllama::start(Mood::Right);
    let settings = ollama.settings();
    let unknown = review([ReviewCause::ColumnsUnknown]);
    assert_eq!(process(&open(&files, &settings)), unknown);

    let processor = open(&files, &settings);
    assert_eq!(process(&processor), unknown);
    assert_eq!(ollama.questions_asked(), 1);
    let workspace = &processor.workspaces()["home"];
    let item = only_item(workspace);
    assert_eq!(
        item.assessment.suggested_columns,
        [TransactionDate, PostingDate, Description, Debit, Credit].map(Some)
    );

    workspace.decide(&confirm_suggestion(&item)).unwrap();

    let item = only_item(workspace);
    assert!(item.group.unknown_columns().is_none() && item.has_csv_answers);
    assert_eq!(process(&processor), review([ReviewCause::PdfMissing]));
    workspace
        .take_back_csv_answers(&item.group.source_set())
        .unwrap();
    assert!(only_item(workspace).group.unknown_columns().is_some());
}

#[test]
fn debug_output_only_says_whether_ai_is_chosen() {
    let files = with_pdf();
    let ollama = FakeOllama::start(Mood::Right);
    for (settings, is_chosen) in [(ollama.settings(), true), (String::new(), false)] {
        let processor = open(&files, &settings);

        let shown = format!("{:?}", processor.workspaces()["home"]);

        assert!(shown.contains(&format!("WorkspaceAi {{ is_chosen: {is_chosen} }}")));
    }
}
