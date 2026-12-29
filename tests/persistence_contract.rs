#[path = "../crates/pdf-statements/tests/support/mod.rs"]
mod pdf;
#[path = "support/processor.rs"]
mod processor;

use std::env;
use std::ops::ControlFlow;
use std::path::Path;
use std::process::{self, Command};

use processor::Processor;
use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::ItemOutcome::{Corrected, Recorded, Unchanged};
use statementproof_application::{ItemOutcome, StatementHistory, start_job};

const CRASH_FOLDER: &str = "STATEMENTPROOF_TEST_CRASH_FOLDER";
const MONTHS: [(&str, &str, &str, &str); 3] = [
    ("Nov", "2026-11", "$0.00", "$10.00"),
    ("Dec", "2026-12", "$10.00", "$20.00"),
    ("Jan", "2027-01", "$20.00", "$30.00"),
];

fn pdf_of(month: usize) -> String {
    let (name, number, opening, closing) = MONTHS[month];
    let year = &number[..4];
    format!(
        "\
Statement period: {name} 1, {year} – {name} 28, {year}
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
{opening}|{closing}|$10.00
Trans date|Post date|Description|Amount (CAD)
{name} 3|{name} 4|SYNTHETIC CAFE|$4.00
{name} 5|{name} 6|SYNTHETIC SHOP|$6.00"
    )
}

fn csv_of(months: &[usize], shop: &str) -> String {
    let rows: String = months
        .iter()
        .map(|month| {
            let number = MONTHS[*month].1;
            format!(
                "{number}-03,{number}-04,SYNTHETIC CAFE,4.00,\n\
                {number}-05,{number}-06,{shop},6.00,\n"
            )
        })
        .collect();
    format!("Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)\n{rows}")
}

fn add_months(processor: &Processor) {
    for month in 0..MONTHS.len() {
        processor.add(
            MONTHS[month].1,
            &csv_of(&[month], "SYNTHETIC SHOP"),
            &pdf_of(month),
        );
    }
}

fn kinds(outcomes: &[Option<ItemOutcome>]) -> Vec<&'static str> {
    outcomes
        .iter()
        .map(|outcome| match outcome {
            None => "unfinished",
            Some(Recorded(_)) => "recorded",
            Some(Unchanged(_)) => "unchanged",
            Some(Corrected(_)) => "corrected",
            Some(ItemOutcome::NeedsReview(_)) => "review",
        })
        .collect()
}

#[test]
fn crash_after_the_first_statement_when_asked() {
    let Some(folder) = env::var_os(CRASH_FOLDER) else {
        return;
    };
    let processor = Processor::in_folder(Path::new(&folder));
    start_job(&processor.take_in(), &mut processor.store()).unwrap();
    processor.run(&processor.latest_job(), &mut |_| process::abort());
}

#[test]
fn a_job_resumes_after_a_crash_and_repeats_nothing() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    add_months(&processor);
    let crashed = Command::new(env::current_exe().unwrap())
        .args(["--exact", "crash_after_the_first_statement_when_asked"])
        .env(CRASH_FOLDER, root.path())
        .output()
        .unwrap();
    assert!(!crashed.status.success());
    assert_eq!(
        kinds(&processor.outcomes()),
        ["recorded", "unfinished", "unfinished"]
    );

    let job = processor.latest_job();
    let mut steps = Vec::new();
    processor.run(&job, &mut |progress| {
        steps.push(progress.finished);
        ControlFlow::Continue(())
    });

    assert_eq!(steps, [2, 3]);
    assert_eq!(processor.latest_job().id, job.id);
    assert_eq!(kinds(&processor.outcomes()), ["recorded"; 3]);
    assert_eq!(processor.store().statements().unwrap().len(), 3);
}

#[test]
fn an_incremental_export_contains_only_new_and_corrected_transactions() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    add_months(&processor);
    processor.process();
    assert_eq!(processor.export(NewAndCorrected).len(), 3);
    assert_eq!(processor.export(NewAndCorrected), []);

    processor.add(
        MONTHS[1].1,
        &csv_of(&[1], "SYNTHETIC SHOP NORTH"),
        &pdf_of(1),
    );
    assert_eq!(
        kinds(&processor.process()),
        ["unchanged", "corrected", "unchanged"]
    );
    let before = processor.outbox();
    assert_eq!(processor.export(NewAndCorrected).len(), 1);

    let corrected: Vec<String> = processor
        .outbox()
        .into_iter()
        .filter(|file| !before.contains(file))
        .collect();
    assert_eq!(corrected.len(), 1);
    assert_eq!(corrected[0].matches("<STMTTRN>").count(), 1);
    assert!(corrected[0].contains("<NAME>SYNTHETIC SHOP NORTH</NAME>"));
    assert_eq!(processor.export(NewAndCorrected), []);
    assert_eq!(processor.export(Everything).len(), 3);
}

#[test]
fn a_csv_that_covers_more_months_creates_no_duplicates() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add("first", &csv_of(&[0], "SYNTHETIC SHOP"), &pdf_of(0));
    processor.process();

    processor.add("first", &csv_of(&[0, 1], "SYNTHETIC SHOP"), &pdf_of(0));
    processor.add("second", &csv_of(&[0, 1], "SYNTHETIC SHOP"), &pdf_of(1));

    assert_eq!(kinds(&processor.process()), ["unchanged", "recorded"]);
    let transactions: usize = processor
        .store()
        .statements()
        .unwrap()
        .iter()
        .map(|recorded| {
            let details = recorded.details.as_ref().unwrap();
            details.statement.contents().transactions.len()
        })
        .sum();
    assert_eq!(transactions, 4);
}
