use std::io::Cursor;

use calamine::{Reader, Xlsx};
use proptest::prelude::{ProptestConfig, Strategy, any, prop_assert_eq, prop_oneof};
use proptest::proptest;
use proptest::test_runner::RngSeed;
use statementproof_application::ExportFormat::{self, Csv};
use statementproof_application::{ExportFiles, ExportedContents, PostedTransaction};
use statementproof_export_files::OfxCsvXlsx;

use crate::made_up::{named, refund, rows_of, write, write_text};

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
            let csv = write_text(Csv, &[named(&description)]);

            for delimiter in *b",;\t" {
                let cells = cells(&csv, delimiter);
                assert!(!cells.iter().any(|cell| runs_as_a_formula(cell)), "{csv}");
            }
        }
    }
}

#[test]
fn a_bank_id_never_runs_as_a_formula_in_a_csv() {
    let refund = PostedTransaction {
        bank_id: Some("=1+1".to_owned()),
        ..refund()
    };
    let csv = write_text(Csv, &[refund]);

    assert!(csv.ends_with(",'=1+1\n"), "{csv}");
}

#[test]
fn a_harmless_description_stays_as_it_is_in_a_csv() {
    for description in HARMLESS {
        assert!(
            cells(&write_text(Csv, &[named(description)]), b',').contains(&description.to_owned())
        );
    }
}

#[test]
fn an_xlsx_file_holds_no_formula() {
    let file = write(ExportFormat::Xlsx, &FORMULAS.map(named)).unwrap();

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
        let transactions = [transaction];
        let expected = Some(ExportedContents::Rows(rows_of(&transactions)));

        for format in [Csv, ExportFormat::Xlsx] {
            let file = write(format, &transactions).unwrap();
            prop_assert_eq!(OfxCsvXlsx.read(format, &file), expected.clone());
        }
    }
}
