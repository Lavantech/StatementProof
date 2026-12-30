use std::io::Cursor;

use calamine::{Reader, Xlsx};
use proptest::prelude::{ProptestConfig, Strategy, any, prop_assert_eq, prop_oneof};
use proptest::proptest;
use proptest::test_runner::RngSeed;
use statementproof_application::{ExportReader, ExportWriter, ExportedContents, PostedTransaction};
use statementproof_csv_xlsx_export::{CsvReader, CsvWriter, XlsxReader, XlsxWriter};

use crate::made_up::{named, refund, rows_of, statement};

const FORMULAS: [&str; 11] = [
    "=1+1",
    "+1",
    "-1",
    "@SUM(A1)",
    "＝1+1",
    " =1+1",
    "\u{a0}=1+1",
    "'=1+1",
    "''=1+1",
    "=\"a\"&\"b\"",
    "=HYPERLINK(\"https://example.com\")",
];
const HARMLESS: [&str; 6] = [
    "SYNTHETIC CAFE",
    "'S SYNTHETIC BAKERY",
    "A=1",
    "10-12 SHOP",
    "NAME@EXAMPLE",
    "",
];

fn csv_of(transaction: PostedTransaction) -> String {
    let file = CsvWriter.write(&statement(&[transaction]).export_only(&[0].into()));
    String::from_utf8(file.unwrap()).unwrap()
}

fn cells(csv: &str, delimiter: u8) -> Vec<String> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .quoting(delimiter == b',')
        .flexible(true)
        .from_reader(csv.as_bytes());
    let records = reader.records().map(Result::unwrap);
    records
        .flat_map(|record| record.iter().map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

fn runs_as_a_formula(cell: &str) -> bool {
    let starts = cell.trim_start().starts_with(['=', '+', '-', '@', '＝']);
    starts && cell.parse::<f64>().is_err()
}

fn text() -> impl Strategy<Value = String> {
    let special = proptest::sample::select(
        &[
            "=", "+", "-", "@", "'", ";", ",", "\"", " ", "\t", "\r\n", "_x0041_",
        ][..],
    );
    let part = prop_oneof![
        special.prop_map(str::to_owned),
        any::<char>().prop_map(String::from)
    ];
    proptest::collection::vec(part, 0..12).prop_map(|parts| parts.concat())
}

#[test]
fn a_description_never_runs_as_a_formula_in_a_csv() {
    for formula in FORMULAS {
        for description in [
            formula.to_owned(),
            format!("SHOP;{formula}"),
            format!("SHOP\t{formula}"),
        ] {
            let csv = csv_of(named(&description));

            for delimiter in *b",;\t" {
                let cells = cells(&csv, delimiter);
                assert!(!cells.iter().any(|cell| runs_as_a_formula(cell)), "{csv}");
            }
        }
    }
}

#[test]
fn a_bank_id_never_runs_as_a_formula_in_a_csv() {
    let csv = csv_of(PostedTransaction {
        bank_id: Some("=1+1".to_owned()),
        ..refund()
    });

    assert!(csv.ends_with(",'=1+1\n"), "{csv}");
}

#[test]
fn a_harmless_description_stays_as_it_is_in_a_csv() {
    for description in HARMLESS {
        assert!(cells(&csv_of(named(description)), b',').contains(&description.to_owned()));
    }
}

#[test]
fn an_xlsx_file_holds_no_formula() {
    let transactions = FORMULAS.map(named);
    let everything = (0..transactions.len()).collect();
    let file = XlsxWriter
        .write(&statement(&transactions).export_only(&everything))
        .unwrap();

    let mut workbook = Xlsx::new(Cursor::new(file)).unwrap();

    let formulas = workbook.worksheet_formula("Transactions").unwrap();
    assert_eq!(formulas.used_cells().count(), 0);
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        rng_seed: RngSeed::Fixed(2026),
        ..ProptestConfig::with_cases(400)
    })]

    #[test]
    fn any_text_reads_back_the_same(description in text(), bank_id in text()) {
        let transaction = PostedTransaction {
            bank_id: Some(bank_id).filter(|id| !id.is_empty()),
            ..named(&description)
        };
        let verified = statement(std::slice::from_ref(&transaction));
        let export = verified.export_only(&[0].into());
        let expected = Ok(ExportedContents::Rows(rows_of(&[transaction])));

        prop_assert_eq!(CsvReader.read(&CsvWriter.write(&export).unwrap()), expected.clone());
        prop_assert_eq!(XlsxReader.read(&XlsxWriter.write(&export).unwrap()), expected);
    }
}
