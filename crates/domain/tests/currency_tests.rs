use statementproof_domain::{Currency, UnsupportedCurrency};

#[test]
fn supported_codes_map_to_their_currency_and_back() {
    for (code, currency) in [
        ("CAD", Currency::Cad),
        ("USD", Currency::Usd),
        ("AUD", Currency::Aud),
    ] {
        assert_eq!(Currency::from_code(code), Ok(currency));
        assert_eq!(currency.code(), code);
    }
}

#[test]
fn any_other_text_is_rejected() {
    for code in ["", "cad", " CAD", "CA", "CADX", "$", "EUR"] {
        assert_eq!(Currency::from_code(code), Err(UnsupportedCurrency));
    }
}

#[test]
fn currencies_without_exactly_100_cents_are_rejected() {
    for code in ["JPY", "KRW", "KWD"] {
        assert_eq!(Currency::from_code(code), Err(UnsupportedCurrency));
    }
}
