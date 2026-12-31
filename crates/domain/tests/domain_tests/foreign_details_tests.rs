use statementproof_domain::ForeignDetails;

fn amount(printed: &str) -> ForeignDetails {
    ForeignDetails {
        amount: Some(printed.to_owned()),
        ..ForeignDetails::default()
    }
}

fn currency(printed: &str) -> ForeignDetails {
    ForeignDetails {
        currency: Some(printed.to_owned()),
        ..ForeignDetails::default()
    }
}

fn rate(printed: &str) -> ForeignDetails {
    ForeignDetails {
        exchange_rate: Some(printed.to_owned()),
        ..ForeignDetails::default()
    }
}

#[test]
fn an_amount_and_a_rate_keep_every_printed_digit() {
    for (printed, read) in [
        ("20.00", "20.00"),
        ("$20.00", "20.00"),
        ("-$1,234.50", "1,234.50"),
        ("€12.00", "12.00"),
        ("EUR120.00", "120.00"),
        ("1 234,50", "1 234,50"),
        ("1\u{a0}234,50", "1\u{a0}234,50"),
        ("5000", "5000"),
        ("(20.00)", "20.00"),
        ("@1.36950", "1.36950"),
        (".73250", ".73250"),
        ("@.73250", ".73250"),
        ("Rs.500", "500"),
    ] {
        assert!(amount(printed).read() == Some(amount(read)), "{printed}");
        assert!(rate(printed).read() == Some(rate(read)), "{printed}");
    }
}

#[test]
fn a_currency_is_read_without_the_number_beside_it() {
    for (printed, read) in [
        ("USD", "USD"),
        ("(USD)", "USD"),
        ("EUR120.00", "EUR"),
        ("€12.00", "€"),
        ("US$20.00", "US$"),
        ("U.S. DOLLAR", "U.S. DOLLAR"),
    ] {
        assert!(
            currency(printed).read() == Some(currency(read)),
            "{printed}"
        );
    }
}

#[test]
fn what_is_no_number_or_no_currency_is_not_read() {
    let too_long = "1".repeat(41);
    for printed in ["", "USD", "20.00 USD 1.36950", "1:2", &too_long] {
        assert!(amount(printed).read().is_none(), "{printed}");
        assert!(rate(printed).read().is_none(), "{printed}");
    }
    let too_long = "A".repeat(41);
    for printed in ["", "20.00", "A1B", "US\tD", &too_long] {
        assert!(currency(printed).read().is_none(), "{printed}");
    }
    assert!(amount(&"1".repeat(40)).read().is_some());
}

#[test]
fn a_purchase_in_the_currency_of_the_statement_has_no_foreign_details() {
    assert!(ForeignDetails::default().read() == Some(ForeignDetails::default()));
}

#[test]
fn missing_details_are_filled_from_others_and_known_ones_stay() {
    let all = |amount: &str, currency: &str, exchange_rate: &str| ForeignDetails {
        amount: Some(amount.to_owned()),
        currency: Some(currency.to_owned()),
        exchange_rate: Some(exchange_rate.to_owned()),
    };
    let known = || all("20.00", "USD", "1.36950");

    assert!(ForeignDetails::default().or(known()) == known());
    assert!(known().or(all("30.00", "EUR", "1.5")) == known());
    assert!(currency("EUR").or(known()) == all("20.00", "EUR", "1.36950"));
}

#[test]
fn foreign_details_stay_out_of_debug_output() {
    assert_eq!(format!("{:?}", amount("20.00")), "ForeignDetails { .. }");
}
