use statementproof_domain::{
    Currency, Date, EntryDates, Money, MoneyError, SourceSign, Transaction,
};

fn date(day: i8) -> Date {
    Date::new(2026, 1, day).unwrap()
}

fn transaction(cents: i64, source_sign: SourceSign) -> Result<Transaction, MoneyError> {
    Transaction::new(
        Some("SYNTHETIC-0001".to_owned()),
        EntryDates::Both {
            transacted: date(5),
            posted: date(7),
        },
        "  SYNTHETIC Coffee #12 ".to_owned(),
        Some("Purchase".to_owned()),
        Money::from_cents(cents, Currency::Cad),
        source_sign,
    )
}

#[test]
fn a_debt_positive_source_is_reversed_for_the_customer() {
    for (source, customer) in [(475, -475), (-10_000, 10_000), (0, 0)] {
        let entry = transaction(source, SourceSign::PurchasesPositive).unwrap();

        assert_eq!(entry.source_amount().cents(), source);
        assert_eq!(entry.customer_amount().cents(), customer);
        assert_eq!(entry.customer_amount().currency(), Currency::Cad);
    }
}

#[test]
fn a_customer_perspective_source_keeps_its_sign() {
    for cents in [-475, 10_000, 0] {
        let entry = transaction(cents, SourceSign::PurchasesNegative).unwrap();

        assert_eq!(entry.source_amount().cents(), cents);
        assert_eq!(entry.customer_amount().cents(), cents);
    }
}

#[test]
fn the_id_dates_description_and_type_are_kept_as_given() {
    let entry = transaction(475, SourceSign::PurchasesPositive).unwrap();

    assert_eq!(entry.source_id(), Some("SYNTHETIC-0001"));
    assert_eq!(entry.transaction_date(), Some(date(5)));
    assert_eq!(entry.posting_date(), Some(date(7)));
    assert_eq!(entry.description(), "  SYNTHETIC Coffee #12 ");
    assert_eq!(entry.source_type(), Some("Purchase"));
}

#[test]
fn impossible_dates_cannot_be_created() {
    for (year, month, day) in [(2026, 2, 29), (1900, 2, 29), (2026, 4, 31), (2026, 13, 1)] {
        assert!(Date::new(year, month, day).is_err());
    }
    assert!(Date::new(2024, 2, 29).is_ok());
}

fn dated(dates: EntryDates) -> Transaction {
    Transaction::new(
        None,
        dates,
        "SYNTHETIC Coffee".to_owned(),
        None,
        Money::from_cents(475, Currency::Cad),
        SourceSign::PurchasesPositive,
    )
    .unwrap()
}

#[test]
fn a_missing_date_is_not_replaced_by_the_other_one() {
    let posted = dated(EntryDates::Posted(date(7)));
    assert_eq!(posted.transaction_date(), None);
    assert_eq!(posted.posting_date(), Some(date(7)));

    let transacted = dated(EntryDates::Transacted(date(5)));
    assert_eq!(transacted.transaction_date(), Some(date(5)));
    assert_eq!(transacted.posting_date(), None);
}

#[test]
fn a_missing_id_stays_missing() {
    assert_eq!(dated(EntryDates::Posted(date(7))).source_id(), None);
}

#[test]
fn a_posting_date_before_the_transaction_date_is_left_for_verification() {
    let entry = dated(EntryDates::Both {
        transacted: date(7),
        posted: date(5),
    });

    assert_eq!(entry.transaction_date(), Some(date(7)));
    assert_eq!(entry.posting_date(), Some(date(5)));
}

#[test]
fn an_amount_that_cannot_be_reversed_is_an_error() {
    let error = transaction(i64::MIN, SourceSign::PurchasesPositive).unwrap_err();

    assert_eq!(error, MoneyError::Overflow);
}

#[test]
fn debug_output_hides_every_value() {
    let entry = transaction(475, SourceSign::PurchasesPositive).unwrap();

    assert_eq!(format!("{entry:?}"), "Transaction { .. }");
}
