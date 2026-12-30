use std::collections::BTreeSet;

use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::{ItemOutcome, ReviewCause};

use crate::processor::Processor;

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

#[test]
fn a_statement_that_adds_up_becomes_one_ofx_file() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add("december", &[PDF]);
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
fn a_statement_that_does_not_add_up_leaves_the_outbox_empty() {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add("december", &[&PDF.replace("$1,000.05", "$1,000.06")]);

    let outcomes = processor.process();

    let causes = BTreeSet::from([ReviewCause::BalanceChangeDiffers]);
    assert_eq!(outcomes, [Some(ItemOutcome::NeedsReview(causes))]);
    assert_eq!(processor.export(Everything), []);
    assert_eq!(processor.outbox(), [""; 0]);
}
