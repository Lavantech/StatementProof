use std::collections::BTreeSet;
use std::env;
use std::path::Path;
use std::process::{self, Command};
use std::sync::atomic::{AtomicBool, Ordering};

use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::ItemResult::{Corrected, NeedsReview, New, Unchanged};
use statementproof_application::{
    ItemResult, ProposalReader, ProposedPages, ProposedRow, ReviewCause, StatementEvidence,
    StatementHistory,
};
use statementproof_domain::Currency;
use statementproof_pdf_statements::PdfStatementReader;

use crate::careful_reader::read_carefully;
use crate::processor::Processor;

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

fn add_months(processor: &Processor) {
    for month in 0..MONTHS.len() {
        processor.add(MONTHS[month].1, &[&pdf_of(month)]);
    }
}

fn kinds(results: &[ItemResult]) -> Vec<&'static str> {
    results
        .iter()
        .map(|result| match result {
            New(_) => "recorded",
            Unchanged(_) => "unchanged",
            Corrected(_) => "corrected",
            NeedsReview(_) => "review",
        })
        .collect()
}

#[derive(Default)]
struct CrashesAtTheSecondStatement {
    has_read_one: AtomicBool,
}

impl ProposalReader for CrashesAtTheSecondStatement {
    fn read_proposals(
        &self,
        evidence: &StatementEvidence,
        currency: Currency,
        proposals: &ProposedPages,
    ) -> Vec<ProposedRow> {
        if self.has_read_one.swap(true, Ordering::Relaxed) {
            process::abort();
        }
        PdfStatementReader.read_proposals(evidence, currency, proposals)
    }
}

#[test]
fn crash_after_the_first_statement_when_asked() {
    let Some(folder) = env::var_os(CRASH_FOLDER) else {
        return;
    };
    let processor = Processor::in_folder(Path::new(&folder));
    processor.process_through(&CrashesAtTheSecondStatement::default(), &read_carefully);
}

#[test]
fn a_crash_loses_nothing_and_repeats_nothing() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    add_months(&processor);
    let crashed = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "persistence_contract::crash_after_the_first_statement_when_asked",
        ])
        .env(CRASH_FOLDER, root.path())
        .output()
        .unwrap();
    assert!(!crashed.status.success());
    assert_eq!(processor.store().statements().unwrap().len(), 1);

    let results = processor.process_with(&|_| panic!("every page was read before"));

    assert_eq!(kinds(&results), ["unchanged", "recorded", "recorded"]);
    assert_eq!(processor.store().statements().unwrap().len(), 3);
}

#[test]
fn an_incremental_export_contains_only_new_transactions() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add(MONTHS[0].1, &[&pdf_of(0)]);
    processor.process();
    assert_eq!(processor.export(NewAndCorrected).len(), 1);
    assert_eq!(processor.export(NewAndCorrected), []);
    let before = processor.outbox();

    processor.add(MONTHS[1].1, &[&pdf_of(1)]);
    assert_eq!(kinds(&processor.process()), ["unchanged", "recorded"]);
    assert_eq!(processor.export(NewAndCorrected).len(), 1);

    let mut added = processor.outbox();
    added.retain(|file| !before.contains(file));
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].matches("<STMTTRN>").count(), 2);
    assert!(added[0].contains("<DTPOSTED>20261204"));
    assert_eq!(processor.export(NewAndCorrected), []);
    assert_eq!(processor.export(Everything).len(), 2);
}

#[test]
fn a_statement_that_changed_after_its_export_waits_for_the_owner() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add(MONTHS[0].1, &[&pdf_of(0)]);
    processor.process();
    processor.export(NewAndCorrected);
    let before = processor.outbox();

    let changed = pdf_of(0).replace("$10.00|$10.00", "$12.00|$10.00");
    let with_another_row = changed + "\nNov 7|Nov 8|SYNTHETIC BOOKS|$2.00";
    processor.add(MONTHS[0].1, &[&with_another_row]);

    let causes = BTreeSet::from([ReviewCause::DiffersFromRecorded]);
    assert_eq!(processor.process(), [NeedsReview(causes)]);
    assert_eq!(processor.export(NewAndCorrected), []);
    assert_eq!(processor.outbox(), before);
}
