use statementproof_domain::{
    Currency, Date, EntryDates, ForeignDetails, Money, Transaction, TransactionKind,
};

fn date(day: i8) -> Date {
    Date::new(2026, 1, day).unwrap()
}

fn dated(dates: EntryDates) -> Transaction {
    Transaction {
        kind: TransactionKind::Purchase,
        category: None,
        bank_id: Some("SYNTHETIC-0001".to_owned()),
        dates,
        description: "SYNTHETIC Coffee #12".to_owned(),
        amount: Money::from_cents(-475, Currency::Cad),
        foreign: ForeignDetails::default(),
    }
}

#[test]
fn impossible_dates_cannot_be_created() {
    for (year, month, day) in [(2026, 2, 29), (1900, 2, 29), (2026, 4, 31), (2026, 13, 1)] {
        assert!(Date::new(year, month, day).is_err());
    }
    assert!(Date::new(2024, 2, 29).is_ok());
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
fn a_posting_date_before_the_transaction_date_is_left_for_verification() {
    let entry = dated(EntryDates::Both {
        transacted: date(7),
        posted: date(5),
    });

    assert_eq!(entry.transaction_date(), Some(date(7)));
    assert_eq!(entry.posting_date(), Some(date(5)));
}

#[test]
fn debug_output_hides_every_value() {
    let entry = dated(EntryDates::Posted(date(7)));

    assert_eq!(format!("{entry:?}"), "Transaction { .. }");
}
