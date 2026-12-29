use syncengine_application::{ConfirmedFacts, RowProblem, StatementParser, StatementProblem};
use syncengine_csv_statements::CsvStatementReader;
use syncengine_domain::SourceSign;

use crate::reading::{parse, parse_with};

#[test]
fn a_row_that_cannot_be_read_says_why() {
    use RowProblem::*;

    for (row, problem) in [
        (
            "2026-03-02,2026-03-03,Purchase,SYNTHETIC,1.00",
            WrongColumnCount,
        ),
        (
            "2026-03-02,2026-03-03,Purchase,SYNTHETIC,1,234.00,CAD",
            WrongColumnCount,
        ),
        (" ", WrongColumnCount),
        (
            "2026-02-29,2026-03-03,Purchase,SYNTHETIC,1.00,CAD",
            InvalidTransactionDate,
        ),
        (
            "2026-03-02,,Purchase,SYNTHETIC,1.00,CAD",
            InvalidPostingDate,
        ),
        (
            "2026-03-02,2026-04-31,Purchase,SYNTHETIC,1.00,CAD",
            InvalidPostingDate,
        ),
        (
            "2026-03-02,2026-03-03,Purchase,  ,1.00,CAD",
            MissingDescription,
        ),
        (
            "2026-03-02,2026-03-03,Purchase,SYNTHETIC,,CAD",
            InvalidAmount,
        ),
        (
            "2026-03-02,2026-03-03,Purchase,SYNTHETIC,1.00,",
            UnsupportedCurrency,
        ),
        (
            "2026-03-02,2026-03-03,Purchase,SYNTHETIC,1.00,EUR",
            UnsupportedCurrency,
        ),
        (
            "2026-03-02,2026-03-03,Payment,SYNTHETIC,1.00,CAD",
            SignContradictsType,
        ),
        (
            "2026-03-02,2026-03-03,Refund,SYNTHETIC,1.00,CAD",
            SignContradictsType,
        ),
    ] {
        let statement = parse_with(
            &format!("transaction date,post date,type,details,amount,currency\n{row}\n"),
            ConfirmedFacts {
                source_sign: Some(SourceSign::PurchasesPositive),
                ..ConfirmedFacts::default()
            },
        );

        assert_eq!(statement.rows.len(), 1);
        assert_eq!(
            *statement.rows[0].outcome.as_ref().unwrap_err(),
            problem,
            "{row}"
        );
    }
}

#[test]
fn a_row_must_have_either_a_debit_or_a_credit() {
    for cells in ["1.00,2.00", ",", "0.00,0.00", "-1.00,", ",-1.00"] {
        let statement = parse(&format!(
            "Date,Description,Debit (CAD),Credit (CAD)\n2026-03-02,SYNTHETIC,{cells}\n"
        ));

        assert_eq!(
            *statement.rows[0].outcome.as_ref().unwrap_err(),
            RowProblem::UnclearDebitOrCredit
        );
    }
}

#[test]
fn a_damaged_row_never_hides_the_rows_around_it() {
    let good = "2026-03-02,Purchase,SYNTHETIC,1.00,CAD";
    let unclosed_quote = "2026-03-02,Purchase,\"SYNTHETIC,1.00,CAD";
    let next_with_quotes = "2026-03-02,Purchase,\"SYNTHETIC\",1.00,CAD";
    let two_rows_on_one_line = format!("{good}\r{good}");
    let document = [
        b"date,type,details,amount,currency",
        good.as_bytes(),
        unclosed_quote.as_bytes(),
        next_with_quotes.as_bytes(),
        b"2026-03-02,Purchase,\xff,1.00,CAD",
        two_rows_on_one_line.as_bytes(),
        good.as_bytes(),
    ]
    .join(&b'\n');

    let statement = CsvStatementReader
        .parse(&document, &ConfirmedFacts::default())
        .unwrap();
    let problems: Vec<(u64, Option<RowProblem>)> = statement
        .rows
        .into_iter()
        .map(|row| (row.line, row.outcome.err()))
        .collect();

    assert_eq!(
        problems,
        [
            (2, None),
            (3, Some(RowProblem::WrongColumnCount)),
            (4, None),
            (5, Some(RowProblem::UnreadableText)),
            (6, Some(RowProblem::UnreadableText)),
            (7, None),
        ]
    );
}

#[test]
fn a_file_with_too_many_rows_is_refused() {
    let rows = |count: usize| {
        let row = "2026-03-02,2026-03-02,Purchase,SYNTHETIC,1.00,CAD\n";
        let header = "transaction date,post date,type,details,amount,currency\n";
        let document = format!("{header}{}", row.repeat(count));
        CsvStatementReader
            .parse(document.as_bytes(), &ConfirmedFacts::default())
            .map(|statement| statement.rows.len())
    };

    assert_eq!(rows(200_000), Ok(200_000));
    assert_eq!(rows(200_001), Err(StatementProblem::TooManyRows));
}
