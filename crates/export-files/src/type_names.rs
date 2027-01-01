use statementproof_domain::TransactionKind::{
    self, CashAdvance, Fee, Interest, OtherCharge, OtherCredit, Payment, Purchase, Refund,
};
use strum::IntoEnumIterator;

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

pub(crate) fn ofx_type(kind: Option<TransactionKind>) -> &'static str {
    match kind {
        Some(Purchase | Refund) => "POS",
        Some(CashAdvance) => "CASH",
        Some(Interest) => "INT",
        Some(Fee) => "FEE",
        Some(Payment) => "PAYMENT",
        Some(OtherCharge | OtherCredit) | None => "OTHER",
    }
}
