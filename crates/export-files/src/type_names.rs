use statementproof_domain::TransactionKind::{
    self, CashAdvance, Fee, Interest, OtherCharge, OtherCredit, Payment, Purchase, Refund,
};
use strum::IntoEnumIterator;

const OFX_TYPES: [(TransactionKind, &str); 4] = [
    (CashAdvance, "CASH"),
    (Interest, "INT"),
    (Fee, "FEE"),
    (Payment, "PAYMENT"),
];

pub(crate) fn name_of(kind: TransactionKind) -> &'static str {
    match kind {
        Purchase => "Purchase",
        CashAdvance => "Cash advance",
        Interest => "Interest",
        Fee => "Fee",
        OtherCharge => "Other charge",
        Payment => "Payment",
        Refund => "Refund",
        OtherCredit => "Other credit",
    }
}

pub(crate) fn kind_named(name: &str) -> Option<TransactionKind> {
    TransactionKind::iter().find(|kind| name_of(*kind) == name)
}

pub(crate) fn ofx_type(kind: Option<TransactionKind>, cents: i64) -> &'static str {
    let by_sign = if cents < 0 { "DEBIT" } else { "CREDIT" };
    let mut named = OFX_TYPES.iter();
    named
        .find(|(named, _)| Some(*named) == kind)
        .map_or(by_sign, |(_, ofx_type)| ofx_type)
}

pub(crate) fn kind_of_ofx_type(ofx_type: &str) -> Option<TransactionKind> {
    let mut named = OFX_TYPES.iter();
    named
        .find(|(_, named)| *named == ofx_type)
        .map(|(kind, _)| *kind)
}
