use statementproof_statement_text::parse_cents;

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
        assert_eq!(parse_cents(amount), Some(cents), "{amount}");
    }
}

#[test]
fn a_comma_before_three_digits_always_separates_thousands() {
    assert_eq!(parse_cents("1,234"), Some(123_400));
    assert_eq!(parse_cents("123,456"), Some(12_345_600));
    assert_eq!(parse_cents("1234,567"), None);
}

#[test]
fn an_unclear_or_inexact_amount_is_refused() {
    for amount in [
        "",
        "-",
        ".",
        "$",
        "()",
        "1.005",
        "1.234,56",
        "84,20",
        ",50",
        "- 84.20",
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
        assert_eq!(parse_cents(amount), None, "{amount}");
    }
}
