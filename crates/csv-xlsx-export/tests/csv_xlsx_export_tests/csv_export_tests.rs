use statementproof_application::{
    ExportReader, ExportWriter, ExportedContents, PostedTransaction, UnreadableExport,
};
use statementproof_csv_xlsx_export::{CsvReader, CsvWriter};

use crate::made_up::{purchase, refund, rows_of, statement};

const EXPECTED: &str = "\
Posting date,Transaction date,Description,Amount,Currency,Account ending,Transaction ID
2026-03-05,2026-03-04,\"CAFÉ SYNTHÉTIQUE, \"\"NORTH\"\"\",-1234.05,CAD,0234,0012345678901234567890
2026-03-09,,SYNTHETIC REFUND,0.07,CAD,0234,
";

fn write(transactions: &[PostedTransaction]) -> String {
    let everything = (0..transactions.len()).collect();
    let file = CsvWriter.write(&statement(transactions).export_only(&everything));
    String::from_utf8(file.unwrap()).unwrap()
}

#[test]
fn a_statement_is_written_as_one_csv_row_for_each_transaction() {
    assert_eq!(write(&[purchase(), refund()]), EXPECTED);
}

#[test]
fn a_written_csv_reads_back_the_same() {
    assert_eq!(
        CsvReader.read(EXPECTED.as_bytes()),
        Ok(ExportedContents::Rows(rows_of(&[purchase(), refund()])))
    );
}

#[test]
fn a_statement_without_transactions_is_only_the_column_names() {
    let file = write(&[]);

    assert_eq!(file.lines().count(), 1);
    assert_eq!(
        CsvReader.read(file.as_bytes()),
        Ok(ExportedContents::Rows(Vec::new()))
    );
}

#[test]
fn a_changed_csv_never_reads_the_same() {
    for (from, to) in [
        ("2026-03-05", "2026-03-06"),
        ("2026-03-04", "2026-03-03"),
        ("2026-03-04", ""),
        ("CAFÉ", "CAFE"),
        ("-1234.05", "1234.05"),
        ("0.07", "0.70"),
        ("CAD", "USD"),
        ("0234,", "234,"),
        ("0012345678901234567890", "1.23456789012346E+19"),
        ("0012345678901234567890", ""),
        ("2026-03-09,,SYNTHETIC REFUND,0.07,CAD,0234,\n", ""),
    ] {
        let changed = EXPECTED.replacen(from, to, 1);
        assert_ne!(changed, EXPECTED, "{from}");
        let read = CsvReader.read(changed.as_bytes()).unwrap();
        let original = ExportedContents::Rows(rows_of(&[purchase(), refund()]));
        assert!(read != original, "{from}");
    }
}

#[test]
fn a_csv_with_a_missing_or_impossible_part_is_refused() {
    for (from, to) in [
        ("Description,Amount", "Amount,Description"),
        ("Posting date", "Posted"),
        ("2026-03-05", ""),
        ("2026-03-05", "2026-02-30"),
        ("2026-03-04", "yesterday"),
        ("-1234.05", "-1234.055"),
        ("-1234.05", "\"-1,234.05\""),
        ("0.07", ""),
        ("CAD,0234,\n", "CAD,0234\n"),
    ] {
        let changed = EXPECTED.replacen(from, to, 1);
        assert_ne!(changed, EXPECTED, "{from}");
        assert_eq!(
            CsvReader.read(changed.as_bytes()),
            Err(UnreadableExport),
            "{from}"
        );
    }
    assert_eq!(CsvReader.read(b""), Err(UnreadableExport));
    assert_eq!(CsvReader.read(&[0xff]), Err(UnreadableExport));
}
