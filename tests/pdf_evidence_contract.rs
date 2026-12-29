#[path = "../crates/pdf-statements/tests/support/mod.rs"]
mod support;

use std::collections::BTreeSet;

use statementproof_application::{
    ConfirmedFacts, EvidenceReader, Finding, FormatDetector, Reconciliation, StatementFact,
    StatementParser, plan_extraction, reconcile,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::ExtractionPlan;
use statementproof_pdf_statements::PdfStatementReader;
use support::statement_pdf;

const CSV: &str = "\
Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)
2026-11-16,2026-11-17,SYNTHETIC GROCER,84.75,
2026-12-01,2026-12-02,SYNTHETIC HOTEL,1000.05,
2026-12-03,2026-12-03,Payment - thank you,,100.05
2026-12-13,2026-12-14,SYNTHETIC SHOP,100.00,
";
const PDF: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$100.00|$1,184.75|$10.00
Trans date|Post date|Description|Amount (CAD)
Nov 16|Nov 17|SYNTHETIC GROCER|$84.75
Dec 1|Dec 2|SYNTHETIC HOTEL|$1,000.05
Dec 3|Dec 3|Payment – thank you|–$100.05
Dec 13|Dec 14|SYNTHETIC SHOP|$100.00";

fn check(csv: &str, pdf: &str) -> Reconciliation {
    let statement = CsvStatementReader
        .parse(csv.as_bytes(), &ConfirmedFacts::default())
        .unwrap();
    let evidence = PdfStatementReader
        .read_evidence(&statement_pdf(&[pdf]))
        .unwrap();
    reconcile(&statement, &evidence)
}

fn findings(csv: &str, pdf: &str) -> Vec<Finding> {
    check(csv, pdf).findings
}

#[test]
fn a_csv_and_its_pdf_are_planned_together() {
    let pdf = statement_pdf(&[PDF]);

    assert_eq!(
        plan_extraction(&[
            CsvStatementReader.detect(CSV.as_bytes()),
            PdfStatementReader.detect(&pdf)
        ]),
        ExtractionPlan::Csv {
            has_pdf_evidence: true
        }
    );
}

#[test]
fn a_csv_that_agrees_with_its_pdf_has_no_findings() {
    assert_eq!(findings(CSV, PDF), []);
}

#[test]
fn an_amount_changed_in_the_csv_is_flagged_everywhere_it_disagrees() {
    assert_eq!(
        findings(&CSV.replace("84.75", "84.57"), PDF),
        [
            Finding::RowNotOnStatement { line: 2 },
            Finding::EntryNotInRows { page: 1, line: 6 },
            Finding::BalanceChangeDiffers,
        ]
    );
}

#[test]
fn a_row_missing_from_the_csv_is_flagged() {
    let without_the_hotel = CSV.replace("2026-12-01,2026-12-02,SYNTHETIC HOTEL,1000.05,\n", "");

    assert_eq!(
        findings(&without_the_hotel, PDF),
        [
            Finding::EntryNotInRows { page: 1, line: 7 },
            Finding::BalanceChangeDiffers,
        ]
    );
}

#[test]
fn a_balance_missing_from_the_pdf_is_flagged() {
    assert_eq!(
        findings(CSV, &PDF.replace("New balance", "Rewards")),
        [Finding::NotFound(StatementFact::ClosingBalance)]
    );
}

#[test]
fn the_pdf_of_another_period_covers_no_row() {
    let other_period = PDF.replace("Nov 15, 2026 – Dec 14, 2026", "Dec 15, 2026 – Jan 14, 2027");
    let result = check(CSV, &other_period);

    assert_eq!(result.rows_not_covered, [2, 3, 4, 5]);
    assert!(result.findings.contains(&Finding::BalanceChangeDiffers));
}

#[test]
fn a_csv_with_an_extra_month_agrees_with_the_pdf_of_one_month() {
    let longer = format!("{CSV}2026-12-20,2026-12-21,SYNTHETIC GARAGE,412.30,\n");

    assert_eq!(
        check(&longer, PDF),
        Reconciliation {
            findings: Vec::new(),
            rows_not_covered: vec![6],
            unproven_posting_dates: BTreeSet::new(),
        }
    );
}
