use syncengine_application::{
    ConfirmedFacts, DateOrder, FormatDetector, MissingFact, ParsedRow, ParsedStatement, RowProblem,
    StatementParser, StatementProblem,
};
use syncengine_csv_statements::CsvStatementReader;
use syncengine_domain::{Currency, Date, SourceFormat, SourceSign};

type ExpectedRow = (u64, Option<Date>, Option<Date>, &'static str, i64, i64);

fn date(month: i8, day: i8) -> Option<Date> {
    Some(Date::new(2026, month, day).unwrap())
}

fn parse(document: &str) -> ParsedStatement {
    parse_with(document, ConfirmedFacts::default())
}

fn parse_with(document: &str, confirmed: ConfirmedFacts) -> ParsedStatement {
    assert_eq!(
        CsvStatementReader.detect(document.as_bytes()),
        SourceFormat::Csv
    );
    CsvStatementReader
        .parse(document.as_bytes(), &confirmed)
        .unwrap()
}

fn assert_rows(rows: &[ParsedRow], expected: &[ExpectedRow]) {
    let actual: Vec<_> = rows
        .iter()
        .map(|row| {
            let transaction = row.outcome.as_ref().unwrap();
            (
                row.line,
                transaction.transaction_date(),
                transaction.posting_date(),
                transaction.description(),
                transaction.source_amount().cents(),
                transaction.customer_amount().cents(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
}

fn source_ids(statement: &ParsedStatement) -> Vec<Option<&str>> {
    statement
        .rows
        .iter()
        .map(|row| row.outcome.as_ref().unwrap().source_id())
        .collect()
}

const TWO_DATES_AND_PURCHASES_POSITIVE: &str = r#""transaction_date","post_date","type","details","amount","currency"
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
fn the_banks_own_transaction_id_is_kept_as_written() {
    for name in [
        "Transaction ID",
        "transaction_id",
        "FITID",
        "Transaction Number",
        "Reference Number",
        "Ref. No.",
    ] {
        let statement = parse(&format!(
            "Date,{name},Description,Debit (CAD),Credit (CAD)\n\
             2026-03-02, 000123 ,SYNTHETIC GROCER,1.00,\n\
             2026-03-03,,SYNTHETIC GROCER,1.00,\n\
             2026-03-04,ab-7/x,SYNTHETIC GROCER,1.00,\n\
             2026-03-04,ab-7/x,SYNTHETIC GROCER,1.00,\n"
        ));

        assert_eq!(
            source_ids(&statement),
            [Some("000123"), None, Some("ab-7/x"), Some("ab-7/x")],
            "{name}"
        );
        assert!(statement.unused_columns.is_empty(), "{name}");
    }
}

#[test]
fn a_transaction_id_is_never_made_up() {
    assert_eq!(
        source_ids(&parse(TWO_DATES_AND_PURCHASES_POSITIVE)),
        [None; 5]
    );
}

#[test]
fn a_column_that_may_not_be_an_id_is_unused() {
    for name in ["Reference", "ID", "Cheque Number", "Account Number"] {
        let statement = parse(&format!(
            "Date,{name},Description,Debit (CAD),Credit (CAD)\n\
             2026-03-02,RENT,SYNTHETIC LANDLORD,1.00,\n"
        ));

        assert_eq!(source_ids(&statement), [None], "{name}");
        assert_eq!(statement.unused_columns, [name]);
    }
}

#[test]
fn a_transaction_id_is_preferred_over_a_reference_number() {
    let statement = parse(
        "Reference Number,Transaction ID,Date,Description,Debit (CAD),Credit (CAD)\n\
         R1,T1,2026-03-02,SYNTHETIC GROCER,1.00,\n",
    );

    assert_eq!(source_ids(&statement), [Some("T1")]);
    assert_eq!(statement.unused_columns, ["Reference Number"]);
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
fn everything_the_file_does_not_settle_is_asked_for_at_once() {
    let document = "Date,Description,Amount\n03/02/2026,SYNTHETIC GROCER,84.20\n";

    assert_eq!(
        CsvStatementReader
            .parse(document.as_bytes(), &ConfirmedFacts::default())
            .unwrap_err(),
        StatementProblem::NeedsConfirmation(vec![
            MissingFact::Currency,
            MissingFact::DateOrder,
            MissingFact::SourceSign,
        ])
    );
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
        columns: Some(names.iter().map(|name| (*name).to_owned()).collect()),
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
