use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, Money, StatementPeriod};

fn date(month: i8, day: i8) -> Date {
    Date::new(2026, month, day).unwrap()
}

#[test]
fn only_the_last_four_digits_of_an_account_are_kept() {
    for printed in [
        "**** **** **** 1234",
        "XXXX-XXXX-XXXX-1234",
        "0000 0000 0000 1234",
        "ending in 1234",
        "1234",
    ] {
        let account = MaskedAccount::from_printed(printed).unwrap();
        assert_eq!(account.last_digits(), "1234", "{printed}");
    }
}

#[test]
fn fewer_than_four_digits_do_not_identify_an_account() {
    for printed in ["", "****", "ending in 123"] {
        assert_eq!(MaskedAccount::from_printed(printed), None, "{printed}");
    }
}

#[test]
fn a_period_includes_its_first_and_last_day() {
    let period = StatementPeriod::new(date(3, 2), date(4, 1)).unwrap();

    assert_eq!((period.first(), period.last()), (date(3, 2), date(4, 1)));
    for (day, expected) in [
        (date(3, 1), false),
        (date(3, 2), true),
        (date(4, 1), true),
        (date(4, 2), false),
    ] {
        assert_eq!(period.contains(day), expected);
    }
}

#[test]
fn days_left_are_counted_up_to_the_last_day() {
    let period = StatementPeriod::new(date(3, 2), date(4, 1)).unwrap();

    for (day, expected) in [(date(3, 2), 30), (date(4, 1), 0), (date(4, 3), -2)] {
        assert_eq!(period.days_left_after(day), expected);
    }
}

#[test]
fn the_days_between_two_periods_are_a_period_of_their_own() {
    let period = |first, last| StatementPeriod::new(first, last).unwrap();
    let march = period(date(3, 1), date(3, 31));

    for (later, between) in [
        (
            period(date(5, 1), date(5, 31)),
            Some((date(4, 1), date(4, 30))),
        ),
        (
            period(date(4, 2), date(4, 30)),
            Some((date(4, 1), date(4, 1))),
        ),
        (period(date(4, 1), date(4, 30)), None),
        (period(date(3, 31), date(4, 30)), None),
    ] {
        let expected = between.map(|(first, last)| period(first, last));
        assert_eq!(march.days_before(later), expected);
    }
}

#[test]
fn periods_overlap_when_they_share_a_day() {
    let period = |first, last| StatementPeriod::new(first, last).unwrap();
    let march = period(date(3, 1), date(3, 31));

    for (other, expected) in [
        (period(date(2, 1), date(2, 28)), false),
        (period(date(2, 1), date(3, 1)), true),
        (period(date(3, 5), date(3, 6)), true),
        (period(date(3, 31), date(4, 30)), true),
        (period(date(4, 1), date(4, 30)), false),
    ] {
        assert_eq!(march.overlaps(other), expected);
        assert_eq!(other.overlaps(march), expected);
    }
}

#[test]
fn a_period_cannot_end_before_it_starts() {
    assert_eq!(StatementPeriod::new(date(4, 1), date(3, 2)), None);
    assert!(StatementPeriod::new(date(4, 1), date(4, 1)).is_some());
}

#[test]
fn a_purchase_adds_to_what_is_owed_and_a_payment_reduces_it() {
    let owed = AmountOwed::from_cents(8_420);
    let amount = |cents| Money::from_cents(cents, Currency::Cad);

    assert_eq!(
        owed.after(amount(-450)),
        Some(AmountOwed::from_cents(8_870))
    );
    assert_eq!(
        owed.after(amount(10_000)),
        Some(AmountOwed::from_cents(-1_580))
    );
    assert_eq!(owed.after(amount(i64::MIN)), None);
}

#[test]
fn debug_output_hides_every_value() {
    let account = MaskedAccount::from_printed("1234").unwrap();
    let period = StatementPeriod::new(date(3, 2), date(4, 1)).unwrap();
    let owed = AmountOwed::from_cents(8_420);

    assert_eq!(
        format!("{account:?} {period:?} {owed:?}"),
        "MaskedAccount { .. } StatementPeriod { .. } AmountOwed { .. }"
    );
}
