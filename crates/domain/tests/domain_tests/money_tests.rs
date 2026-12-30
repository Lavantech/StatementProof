use statementproof_domain::Currency::{Cad, Usd};
use statementproof_domain::Money;

#[test]
fn an_amount_keeps_its_cents_and_currency() {
    assert_ne!(Money::from_cents(100, Cad), Money::from_cents(100, Usd));
    for cents in [i64::MIN, -1, 0, 1, i64::MAX] {
        let money = Money::from_cents(cents, Cad);

        assert_eq!(money.cents(), cents);
        assert_eq!(money.currency(), Cad);
    }
}

#[test]
fn debug_output_hides_the_amount() {
    let output = format!("{:?}", Money::from_cents(123_456, Cad));

    assert_eq!(output, "Money { currency: Cad, .. }");
}
