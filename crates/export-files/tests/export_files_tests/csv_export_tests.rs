use statementproof_application::ExportFormat::Csv;
use statementproof_application::{ExportFiles, ExportedContents};
use statementproof_export_files::OfxCsvXlsx;

use crate::made_up::{detailed_purchase, refund, rows_of, write_text};

const EXPECTED: &str = "\
Posting date,Transaction date,Type,Description,Category,Amount,Currency,Foreign amount,Foreign currency,Exchange rate,Account ending,Transaction ID
2026-03-05,2026-03-04,Purchase,\"CAFÉ SYNTHÉTIQUE, \"\"NORTH\"\"\",\"TRAVEL, FOOD\",-1234.05,CAD,\"1,002.80\",EUR,1.23060,0234,0012345678901234567890
2026-03-09,,Refund,SYNTHETIC REFUND,,0.07,CAD,,,,0234,
";

#[test]
fn a_statement_is_written_as_one_csv_row_for_each_transaction() {
    assert_eq!(write_text(Csv, &[detailed_purchase(), refund()]), EXPECTED);
}

#[test]
fn a_written_csv_reads_back_the_same() {
    assert_eq!(
        OfxCsvXlsx.read(Csv, EXPECTED.as_bytes()),
        Some(ExportedContents::Rows(rows_of(&[
            detailed_purchase(),
            refund()
        ])))
    );
}

#[test]
fn a_statement_without_transactions_is_only_the_column_names() {
    let file = write_text(Csv, &[]);

    assert_eq!(file.lines().count(), 1);
    assert_eq!(
        OfxCsvXlsx.read(Csv, file.as_bytes()),
        Some(ExportedContents::Rows(Vec::new()))
    );
}

#[test]
fn a_changed_csv_never_reads_the_same() {
    for (from, to) in [
        ("2026-03-05", "2026-03-06"),
        ("2026-03-04", "2026-03-03"),
        ("2026-03-04", ""),
        ("Purchase", "Cash advance"),
        ("Purchase", ""),
        ("CAFÉ", "CAFE"),
        ("TRAVEL", "TRAVELS"),
        ("\"TRAVEL, FOOD\"", ""),
        ("-1234.05", "1234.05"),
        ("0.07", "0.70"),
        ("CAD", "USD"),
        ("0234,", "234,"),
        ("0012345678901234567890", "1.23456789012346E+19"),
        ("0012345678901234567890", ""),
        (
            "2026-03-09,,Refund,SYNTHETIC REFUND,,0.07,CAD,,,,0234,\n",
            "",
        ),
        ("1,002.80", "1,002.8"),
        ("EUR", "USD"),
        ("1.23060", "1.2306"),
        ("1.23060", ""),
    ] {
        let changed = EXPECTED.replacen(from, to, 1);
        assert_ne!(changed, EXPECTED, "{from}");
        let read = OfxCsvXlsx.read(Csv, changed.as_bytes()).unwrap();
        let original = ExportedContents::Rows(rows_of(&[detailed_purchase(), refund()]));
        assert!(read != original, "{from}");
    }
}

#[test]
fn a_csv_with_a_missing_or_impossible_part_is_refused() {
    for (from, to) in [
        ("Type,Description", "Description,Type"),
        ("Posting date", "Posted"),
        ("2026-03-05", ""),
        ("2026-03-05", "2026-02-30"),
        ("2026-03-04", "yesterday"),
        ("Purchase", "Sale"),
        ("Purchase", "purchase"),
        ("-1234.05", "-1234.055"),
        ("-1234.05", "\"-1,234.05\""),
        ("0.07", ""),
        ("CAD,,,,0234,\n", "CAD,,,,0234\n"),
    ] {
        let changed = EXPECTED.replacen(from, to, 1);
        assert_ne!(changed, EXPECTED, "{from}");
        assert_eq!(OfxCsvXlsx.read(Csv, changed.as_bytes()), None, "{from}");
    }
    assert_eq!(OfxCsvXlsx.read(Csv, b""), None);
    assert_eq!(OfxCsvXlsx.read(Csv, &[0xff]), None);
}
