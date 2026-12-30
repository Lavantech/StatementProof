use statementproof_application::{ConfirmedFacts, RowProblem, StatementParser};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::SourceSign;

fn source_cents(amount: &str) -> Result<i64, RowProblem> {
    let document = format!("Date;Description;Amount (CAD)\n2026-03-02;SYNTHETIC;{amount}\n");
    let confirmed = ConfirmedFacts {
        source_sign: Some(SourceSign::PurchasesPositive),
        ..ConfirmedFacts::default()
    };
    let mut statement = CsvStatementReader
        .parse(document.as_bytes(), &confirmed)
        .unwrap();
    assert_eq!(statement.rows.len(), 1);
    statement
        .rows
        .remove(0)
        .outcome
        .map(|transaction| transaction.source_amount().cents())
}

#[test]
fn amounts_are_exact_in_every_supported_style() {
    for (amount, cents) in [
        ("0", 0),
        ("0.01", 1),
        ("0.29", 29),
        ("1.1", 110),
        (".5", 50),
        ("19.99", 1_999),
        ("-215.4", -21_540),
        ("+5.00", 500),
        ("$5.00", 500),
        ("-$5.00", -500),
        ("$-5.00", -500),
        ("(5.00)", -500),
        ("($1,234.56)", -123_456),
        ("1234.56", 123_456),
        ("1,234.56", 123_456),
        ("12,345,678.90", 1_234_567_890),
        (" 5.00 ", 500),
        ("92233720368547758.07", i64::MAX),
    ] {
        assert_eq!(source_cents(amount), Ok(cents), "{amount}");
    }
}

#[test]
fn french_amounts_have_a_decimal_comma_and_spaces_between_thousands() {
    for (amount, cents) in [
        ("84,20", 8_420),
        ("0,5", 50),
        ("1234,56", 123_456),
        ("1 234,56", 123_456),
        ("1\u{a0}234,56", 123_456),
        ("1\u{202f}234,56", 123_456),
        ("12 345 678,90", 1_234_567_890),
        ("999 999,99", 99_999_999),
        ("1 234", 123_400),
        ("-1 234,56", -123_456),
        ("+1 234,56", 123_456),
        ("(1 234,56)", -123_456),
        ("1 234,56 $", 123_456),
        ("-84,20\u{a0}$", -8_420),
        ("(84,20 $)", -8_420),
        ("84,20$", 8_420),
        ("5 $", 500),
    ] {
        assert_eq!(source_cents(amount), Ok(cents), "{amount}");
    }
}

#[test]
fn a_comma_before_three_digits_always_separates_thousands() {
    assert_eq!(source_cents("1,234"), Ok(123_400));
    assert_eq!(source_cents("123,456"), Ok(12_345_600));
    assert_eq!(source_cents("1234,567"), Err(RowProblem::InvalidAmount));
    assert_eq!(source_cents("1 234,567"), Err(RowProblem::InvalidAmount));
}

#[test]
fn an_unclear_or_inexact_amount_is_a_problem() {
    for amount in [
        "",
        "-",
        ".",
        "$",
        "()",
        "1.005",
        "1.234,56",
        "1 23,45",
        "1234 567,89",
        "1 2345,67",
        "1  234,56",
        "1 234,",
        "1 234,5,6",
        ",50",
        "- 84,20",
        "84,20-",
        "84,20 CR",
        "84,20 $$",
        "84.20 $",
        "1,23,456.00",
        ",123",
        "1,234,",
        "1,234.5,6",
        "1 234.56",
        "1_000",
        "1e3",
        "--5",
        "5-",
        "(-5.00)",
        "5.00 CR",
        "\u{20ac}5.00",
        "92233720368547758.08",
    ] {
        assert_eq!(
            source_cents(amount),
            Err(RowProblem::InvalidAmount),
            "{amount}"
        );
    }
}

#[test]
fn every_amount_is_found_in_a_file_that_cannot_be_read() {
    let amounts = |document: &str| {
        let amounts = CsvStatementReader.amounts_in(document.as_bytes());
        amounts.into_iter().collect::<Vec<u64>>()
    };

    assert_eq!(
        amounts("Datum;Bedrag\n2026-03-05;-4.50\r\n2026-03-06;\"1,100.25\"\n\n"),
        [450, 110_025]
    );
    assert!(amounts("Datum;Bedrag\n5 mars;1 100,25\n").contains(&110_025));
    assert_eq!(amounts("a\tb\n5 March\t$4.50\n6 March\t(3.00)"), [300, 450]);
    assert_eq!(amounts("a shopping list\n"), []);
}
