#[path = "../crates/pdf-statements/tests/support/mod.rs"]
mod pdf;
#[path = "support/processor.rs"]
mod processor;

use std::collections::BTreeSet;

use processor::Processor;
use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::{ItemOutcome, ReviewCause};

const PDF: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$100.00|$1,009.50|$10.00
Trans date|Post date|Description|Amount (CAD)
Nov 16|Nov 17|SYNTHETIC CAFE|$4.75
Nov 16|Nov 17|SYNTHETIC CAFE|$4.75
Dec 1|Dec 2|SYNTHETIC HOTEL|$1,000.05
Dec 3|Dec 3|Payment – thank you|–$100.05";
const WITHOUT_IDS: &str = "\
Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)
2026-11-16,2026-11-17,SYNTHETIC CAFE,4.75,
2026-11-16,2026-11-17,SYNTHETIC CAFE,4.75,
2026-12-01,2026-12-02,SYNTHETIC HOTEL,1000.05,
2026-12-03,2026-12-03,Payment - thank you,,100.05
";
const WITH_IDS: &str = "\
Transaction ID,Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)
A-1,2026-11-16,2026-11-17,SYNTHETIC CAFE,4.75,
A-2,2026-11-16,2026-11-17,SYNTHETIC CAFE,4.75,
A-3,2026-12-01,2026-12-02,SYNTHETIC HOTEL,1000.05,
A-4,2026-12-03,2026-12-03,Payment - thank you,,100.05
";

#[test]
fn a_csv_that_agrees_with_its_pdf_becomes_one_ofx_file() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add("december", WITHOUT_IDS, PDF);
    processor.process();

    let first = processor.export(NewAndCorrected);
    let again = processor.export(Everything);

    assert_eq!(first, again);
    let exported = first[0].result.as_ref().unwrap();
    assert_eq!(exported.transactions, 4);
    let file = &exported.file;
    assert!(file.name.starts_with("card-1234-2026-12-14-"));
    assert!(file.name.ends_with(".ofx"));
    let files = processor.outbox();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].matches("<TRNAMT>-4.75</TRNAMT>").count(), 2);
    assert_eq!(files[0].matches("<TRNAMT>-1000.05</TRNAMT>").count(), 1);
    assert_eq!(files[0].matches("<TRNAMT>100.05</TRNAMT>").count(), 1);
    assert!(files[0].contains("<BALAMT>-1009.50</BALAMT>"));
    assert!(!files[0].contains("FITID"));
}

#[test]
fn the_banks_own_ids_reach_the_ofx_file() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add("december", WITH_IDS, PDF);
    processor.process();

    processor.export(NewAndCorrected);

    let file = &processor.outbox()[0];
    for id in ["A-1", "A-2", "A-3", "A-4"] {
        assert_eq!(file.matches(&format!("<FITID>{id}</FITID>")).count(), 1);
    }
}

#[test]
fn a_csv_that_disagrees_with_its_pdf_leaves_the_outbox_empty() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add("december", &WITHOUT_IDS.replace("1000.05", "1000.06"), PDF);

    let outcomes = processor.process();

    let causes = BTreeSet::from([
        ReviewCause::CsvRowNotOnPdf,
        ReviewCause::PdfEntryNotInCsv,
        ReviewCause::BalanceChangeDiffers,
    ]);
    assert_eq!(outcomes, [Some(ItemOutcome::NeedsReview(causes))]);
    assert_eq!(processor.export(Everything), []);
    assert_eq!(processor.outbox(), [""; 0]);
}
