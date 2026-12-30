use statementproof_application::{
    ConfirmedColumns, ConfirmedFacts, DateOrder, FormatDetector, MissingFact, ParsedRow,
    RowProblem, StatementParser, StatementProblem,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::{Currency, SourceFormat, SourceSign};

use crate::reading::{assert_rows, date, parse_with};

#[test]
fn everything_the_file_does_not_settle_is_asked_for_at_once() {
    let document = "Date,Description,Amount\n03/02/2026,SYNTHETIC GROCER,84.20\n";

    assert_eq!(
        CsvStatementReader
            .parse(document.as_bytes(), &ConfirmedFacts::default())
            .unwrap_err(),
        StatementProblem::NeedsConfirmation(vec![MissingFact::Currency, MissingFact::DateOrder,])
    );
}

#[test]
fn a_currency_that_no_column_names_is_asked_for() {
    for document in [
        "Date,Description,Amount\n2026-03-02,SYNTHETIC GROCER,84.20\n",
        "Date,Description,Debit,Credit\n2026-03-02,SYNTHETIC GROCER,84.20,\n",
    ] {
        assert_eq!(
            CsvStatementReader.parse(document.as_bytes(), &ConfirmedFacts::default()),
            Err(StatementProblem::NeedsConfirmation(vec![
                MissingFact::Currency
            ]))
        );
    }
}

#[test]
fn an_unknown_direction_is_reported_once_everything_else_is_known() {
    let document = "Date,Description,Amount\n03/02/2026,SYNTHETIC GROCER,84.20\n";
    let in_canadian_dollars = ConfirmedFacts {
        currency: Some(Currency::Cad),
        ..ConfirmedFacts::default()
    };
    let everything_else = ConfirmedFacts {
        date_order: Some(DateOrder::DayFirst),
        ..in_canadian_dollars.clone()
    };

    for (confirmed, problem) in [
        (
            in_canadian_dollars,
            StatementProblem::NeedsConfirmation(vec![MissingFact::DateOrder]),
        ),
        (everything_else, StatementProblem::DirectionUnknown),
    ] {
        assert_eq!(
            CsvStatementReader.parse(document.as_bytes(), &confirmed),
            Err(problem)
        );
    }
}

#[test]
fn confirmed_facts_complete_a_statement() {
    let document = "Date,Description,Amount\n03/02/2026,SYNTHETIC GROCER,84.20\n";
    let statement = parse_with(
        document,
        ConfirmedFacts {
            currency: Some(Currency::Cad),
            date_order: Some(DateOrder::DayFirst),
            source_sign: Some(SourceSign::PurchasesPositive),
            columns: None,
        },
    );

    assert_rows(
        &statement.rows,
        &[(2, None, date(2, 3), "SYNTHETIC GROCER", 8_420, -8_420)],
    );
    let transaction = statement.rows[0].outcome.as_ref().unwrap();
    assert_eq!(transaction.source_amount().currency(), Currency::Cad);
}

#[test]
fn a_currency_stated_in_the_file_wins_over_the_confirmed_one() {
    let confirmed = ConfirmedFacts {
        currency: Some(Currency::Aud),
        source_sign: Some(SourceSign::PurchasesPositive),
        ..ConfirmedFacts::default()
    };
    for document in [
        "Date,Description,Amount,Currency\n2026-03-02,SYNTHETIC,1.00,USD\n",
        "Date,Description,Amount (USD)\n2026-03-02,SYNTHETIC,1.00\n",
        "Date,Description,USD$\n2026-03-02,SYNTHETIC,1.00\n",
    ] {
        let statement = parse_with(document, confirmed.clone());
        let transaction = statement.rows[0].outcome.as_ref().unwrap();

        assert_eq!(transaction.source_amount().currency(), Currency::Usd);
    }
}

#[test]
fn a_statement_with_one_amount_column_per_currency_is_read() {
    let statement = parse_with(
        "Account Type,Transaction Date,Cheque Number,Description 1,Description 2,CAD$,USD$\n\
         Card,3/2/2026,,SYNTHETIC GROCER,,-84.20,\n\
         Card,3/25/2026,,SYNTHETIC SHOP,,,-10.00\n\
         Card,3/26/2026,,SYNTHETIC SHOP,,-1.00,-2.00\n\
         Card,3/27/2026,,SYNTHETIC SHOP,,,\n",
        ConfirmedFacts {
            source_sign: Some(SourceSign::PurchasesNegative),
            ..ConfirmedFacts::default()
        },
    );

    assert_rows(
        &statement.rows[..2],
        &[
            (2, date(3, 2), None, "SYNTHETIC GROCER", -8_420, -8_420),
            (3, date(3, 25), None, "SYNTHETIC SHOP", -1_000, -1_000),
        ],
    );
    assert_eq!(
        statement.unused_columns,
        ["Account Type", "Cheque Number", "Description 2"]
    );
    let currency = |row: &ParsedRow| row.outcome.as_ref().unwrap().source_amount().currency();
    assert_eq!(currency(&statement.rows[0]), Currency::Cad);
    assert_eq!(currency(&statement.rows[1]), Currency::Usd);
    for row in &statement.rows[2..] {
        assert_eq!(
            *row.outcome.as_ref().unwrap_err(),
            RowProblem::InvalidAmount
        );
    }
}

const WITHOUT_HEADER: &str = "03/02/2026,SYNTHETIC GROCER,84.20,,915.80\n\
                              03/25/2026,SYNTHETIC EMPLOYER,,2000.00,2915.80\n";

fn confirmed_columns(names: &[&str]) -> ConfirmedFacts {
    ConfirmedFacts {
        columns: Some(ConfirmedColumns::Named(
            names.iter().map(|name| (*name).to_owned()).collect(),
        )),
        currency: Some(Currency::Cad),
        ..ConfirmedFacts::default()
    }
}

#[test]
fn a_statement_without_a_header_asks_for_its_columns() {
    assert_eq!(
        CsvStatementReader.detect(WITHOUT_HEADER.as_bytes()),
        SourceFormat::Csv
    );
    assert_eq!(
        CsvStatementReader
            .parse(WITHOUT_HEADER.as_bytes(), &ConfirmedFacts::default())
            .unwrap_err(),
        StatementProblem::NeedsConfirmation(vec![MissingFact::Columns])
    );
}

#[test]
fn confirmed_columns_read_every_line_including_the_first() {
    let statement = parse_with(
        WITHOUT_HEADER,
        confirmed_columns(&["Date", "Description", "Debit", "Credit", "Balance"]),
    );

    assert_eq!(statement.header_line, None);
    assert_eq!(statement.unused_columns, ["Balance"]);
    assert_rows(
        &statement.rows,
        &[
            (1, None, date(3, 2), "SYNTHETIC GROCER", 8_420, -8_420),
            (2, None, date(3, 25), "SYNTHETIC EMPLOYER", 200_000, 200_000),
        ],
    );
}

#[test]
fn confirmed_columns_that_do_not_fit_the_file_are_refused() {
    for names in [
        &["Date", "Description", "Debit", "Credit"][..],
        &["Date", "Description", "Unknown", "Other", "Balance"],
    ] {
        assert_eq!(
            CsvStatementReader
                .parse(WITHOUT_HEADER.as_bytes(), &confirmed_columns(names))
                .unwrap_err(),
            StatementProblem::UnrecognizedLayout
        );
    }
}

#[test]
fn a_file_without_a_transaction_is_not_asked_for_its_columns() {
    assert_eq!(
        CsvStatementReader
            .parse(b"SYNTHETIC NOTE\n", &ConfirmedFacts::default())
            .unwrap_err(),
        StatementProblem::UnrecognizedLayout
    );
}
