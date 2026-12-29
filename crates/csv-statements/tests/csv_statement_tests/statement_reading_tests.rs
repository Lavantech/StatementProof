use statementproof_application::{ConfirmedFacts, FormatDetector};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::{Currency, SourceFormat};

use crate::reading::{ExpectedRow, assert_rows, date, parse, parse_with};

pub(crate) const TWO_DATES_AND_PURCHASES_POSITIVE: &str = r#""transaction_date","post_date","type","details","amount","currency"
"2026-03-02","2026-03-03","Purchase","SYNTHETIC GROCER","84.2","CAD"
"2026-03-05","2026-03-05","Purchase","SYNTHETIC TRANSIT","3.35","CAD"
"2026-03-05","2026-03-05","Purchase","SYNTHETIC TRANSIT","3.35","CAD"
"2026-03-30","2026-04-02","Cash advance","SYNTHETIC TRANSFER, EAST","1250","CAD"
"2026-04-01","2026-04-01","Payment","SYNTHETIC PAYMENT","-215.4","CAD"
"#;

fn two_dates_and_purchases_positive_rows() -> [ExpectedRow; 5] {
    let transit = "SYNTHETIC TRANSIT";
    [
        (2, date(3, 2), date(3, 3), "SYNTHETIC GROCER", 8_420, -8_420),
        (3, date(3, 5), date(3, 5), transit, 335, -335),
        (4, date(3, 5), date(3, 5), transit, 335, -335),
        (
            5,
            date(3, 30),
            date(4, 2),
            "SYNTHETIC TRANSFER, EAST",
            125_000,
            -125_000,
        ),
        (
            6,
            date(4, 1),
            date(4, 1),
            "SYNTHETIC PAYMENT",
            -21_540,
            21_540,
        ),
    ]
}

#[test]
fn a_statement_that_states_everything_is_read_without_confirmation() {
    let statement = parse(TWO_DATES_AND_PURCHASES_POSITIVE);

    assert_rows(&statement.rows, &two_dates_and_purchases_positive_rows());
    assert_eq!(statement.header_line, Some(1));
    assert!(statement.unused_columns.is_empty());
    let types: Vec<_> = statement
        .rows
        .iter()
        .map(|row| row.outcome.as_ref().unwrap().source_type().unwrap())
        .collect();
    assert_eq!(
        types,
        [
            "Purchase",
            "Purchase",
            "Purchase",
            "Cash advance",
            "Payment"
        ]
    );
}

#[test]
fn a_statement_with_purchases_negative_and_month_first_dates_is_read() {
    let statement = parse_with(
        "Transaction Date,Post Date,Description,Category,Type,Amount,Memo\n\
         03/02/2026,03/03/2026,SYNTHETIC GROCER,Food,Sale,-84.20,\n\
         03/14/2026,03/15/2026,SYNTHETIC SHOP,Home,Return,\"1,012.50\",\n\
         03/20/2026,03/20/2026,Thank you,,Payment,215.40,\n",
        ConfirmedFacts {
            currency: Some(Currency::Usd),
            ..ConfirmedFacts::default()
        },
    );

    assert_rows(
        &statement.rows,
        &[
            (
                2,
                date(3, 2),
                date(3, 3),
                "SYNTHETIC GROCER",
                -8_420,
                -8_420,
            ),
            (
                3,
                date(3, 14),
                date(3, 15),
                "SYNTHETIC SHOP",
                101_250,
                101_250,
            ),
            (4, date(3, 20), date(3, 20), "Thank you", 21_540, 21_540),
        ],
    );
    assert_eq!(statement.unused_columns, ["Category", "Memo"]);
}

#[test]
fn a_statement_with_debit_and_credit_columns_and_day_first_dates_is_read() {
    let statement = parse_with(
        "Date;Narrative;Debit;Credit;Balance\r\n\
         02/03/2026;SYNTHETIC GROCER;84.20;;915.80\r\n\
         25/03/2026;SYNTHETIC EMPLOYER;;2000.00;2915.80\r\n",
        ConfirmedFacts {
            currency: Some(Currency::Aud),
            ..ConfirmedFacts::default()
        },
    );

    assert_rows(
        &statement.rows,
        &[
            (2, None, date(3, 2), "SYNTHETIC GROCER", 8_420, -8_420),
            (3, None, date(3, 25), "SYNTHETIC EMPLOYER", 200_000, 200_000),
        ],
    );
    assert_eq!(statement.unused_columns, ["Balance"]);
}

#[test]
fn text_above_the_header_is_skipped_and_the_header_line_is_reported() {
    let statement = parse(
        "Statement of account\n\
         \n\
         Transaction Date\tDescription\tWithdrawals (CAD)\tDeposits (CAD)\n\
         Mar 2, 2026\tSYNTHETIC GROCER\t$84.20\t\n\
         Mar 5, 2026\tSYNTHETIC EMPLOYER\t0.00\t$2,000.00\n",
    );

    assert_eq!(statement.header_line, Some(3));
    assert_rows(
        &statement.rows,
        &[
            (4, date(3, 2), None, "SYNTHETIC GROCER", 8_420, -8_420),
            (5, date(3, 5), None, "SYNTHETIC EMPLOYER", 200_000, 200_000),
        ],
    );
}

#[test]
fn a_plain_date_beside_a_posting_date_is_the_transaction_date() {
    for document in [
        "Date,Posted Date,Description,Debit (CAD),Credit (CAD)\n2026-03-02,2026-03-03,SYNTHETIC,1.00,\n",
        "Transaction Date,Date,Description,Debit (CAD),Credit (CAD)\n2026-03-02,2026-03-03,SYNTHETIC,1.00,\n",
    ] {
        assert_rows(
            &parse(document).rows,
            &[(2, date(3, 2), date(3, 3), "SYNTHETIC", 100, -100)],
        );
    }
}

#[test]
fn a_header_is_only_looked_for_in_the_first_50_lines() {
    let header_on_line =
        |line: usize| format!("{}Date,Description,Amount\n", "\n".repeat(line - 1));

    assert_eq!(
        CsvStatementReader.detect(header_on_line(50).as_bytes()),
        SourceFormat::Csv
    );
    assert_eq!(
        CsvStatementReader.detect(header_on_line(51).as_bytes()),
        SourceFormat::Unknown
    );
}

#[test]
fn line_endings_a_byte_order_mark_and_blank_lines_change_nothing() {
    let original = TWO_DATES_AND_PURCHASES_POSITIVE;
    for document in [
        original.replace('\n', "\r\n"),
        format!("\u{feff}{original}"),
        original.trim_end().to_owned(),
        format!("{original}\r\n\n"),
    ] {
        assert_rows(
            &parse(&document).rows,
            &two_dates_and_purchases_positive_rows(),
        );
    }
}

#[test]
fn a_statement_without_rows_is_recognized_and_empty() {
    assert!(parse("Date,Description,Amount").rows.is_empty());
}

#[test]
fn debug_output_hides_statement_data() {
    let output = format!("{:?}", parse(TWO_DATES_AND_PURCHASES_POSITIVE));

    for secret in [
        "SYNTHETIC",
        "synthetic",
        "2026",
        "8420",
        "84.2",
        "21540",
        "Purchase",
    ] {
        assert!(!output.contains(secret));
    }
}
