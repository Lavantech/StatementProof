use statementproof_domain::TransactionKind::{
    self, CashAdvance, Fee, Interest, OtherCharge, OtherCredit, Payment, Purchase, Refund,
};
use strum::IntoEnumIterator;

#[test]
fn every_kind_has_a_code_that_never_changes() {
    let codes: Vec<&str> = TransactionKind::iter().map(TransactionKind::code).collect();

    assert_eq!(
        codes,
        [
            "purchase",
            "cash_advance",
            "interest",
            "fee",
            "other_charge",
            "payment",
            "refund",
            "other_credit",
        ]
    );
}

#[test]
fn a_kind_is_read_from_its_code_only() {
    for kind in TransactionKind::iter() {
        assert_eq!(kind.code().parse(), Ok(kind));
    }
    for unknown in ["", "Purchase", "sideways"] {
        assert!(unknown.parse::<TransactionKind>().is_err(), "{unknown}");
    }
}

#[test]
fn charges_increase_the_debt_and_credits_reduce_it() {
    let (charges, credits): (Vec<_>, Vec<_>) =
        TransactionKind::iter().partition(|kind| kind.increases_debt());

    assert_eq!(charges, [Purchase, CashAdvance, Interest, Fee, OtherCharge]);
    assert_eq!(credits, [Payment, Refund, OtherCredit]);
}
