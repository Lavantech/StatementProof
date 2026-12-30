use statementproof_domain::Currency::{Cad, Usd};
use statementproof_domain::{Money, MoneyError};

#[test]
fn an_amount_keeps_its_cents_and_currency() {
    for cents in [i64::MIN, -1, 0, 1, i64::MAX] {
        let money = Money::from_cents(cents, Cad);

        assert_eq!(money.cents(), cents);
        assert_eq!(money.currency(), Cad);
    }
}

#[test]
fn repeated_additions_stay_exact() {
    let mut total = Money::from_cents(0, Cad);
    for _ in 0..10 {
        total = total.checked_add(Money::from_cents(10, Cad)).unwrap();
    }

    assert_eq!(total.cents(), 100);
}

#[test]
fn amounts_with_opposite_signs_cancel_out() {
    let purchase = Money::from_cents(-1_999, Usd);
    let refund = Money::from_cents(1_999, Usd);

    let total = purchase.checked_add(refund).unwrap();

    assert_eq!(total.cents(), 0);
    assert_eq!(total.currency(), Usd);
}

#[test]
fn different_currencies_never_combine() {
    let cad = Money::from_cents(100, Cad);
    let usd = Money::from_cents(100, Usd);

    assert_ne!(cad, usd);
    assert_eq!(cad.checked_add(usd), Err(MoneyError::CurrencyMismatch));
    assert_eq!(usd.checked_add(cad), Err(MoneyError::CurrencyMismatch));
    assert_eq!(
        cad.checked_add(Money::from_cents(0, Usd)),
        Err(MoneyError::CurrencyMismatch)
    );
}

#[test]
fn overflow_is_an_error_in_both_directions() {
    let one = Money::from_cents(1, Cad);
    let minus_one = Money::from_cents(-1, Cad);
    let largest = Money::from_cents(i64::MAX, Cad);
    let smallest = Money::from_cents(i64::MIN, Cad);

    assert_eq!(largest.checked_add(one), Err(MoneyError::Overflow));
    assert_eq!(smallest.checked_add(minus_one), Err(MoneyError::Overflow));
    assert_eq!(smallest.checked_neg(), Err(MoneyError::Overflow));
}

#[test]
fn reversing_the_sign_keeps_the_currency() {
    for (cents, reversed) in [(4_750, -4_750), (-4_750, 4_750), (0, 0)] {
        let result = Money::from_cents(cents, Usd).checked_neg().unwrap();

        assert_eq!(result.cents(), reversed);
        assert_eq!(result.currency(), Usd);
    }
}

#[test]
fn debug_output_hides_the_amount() {
    let output = format!("{:?}", Money::from_cents(123_456, Cad));

    assert_eq!(output, "Money { currency: Cad, .. }");
}
