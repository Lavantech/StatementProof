use statementproof_application::Confirmation;

pub(super) const ACCOUNT: &str = "account";
pub(super) const FIRST_DAY: &str = "first_day";
pub(super) const LAST_DAY: &str = "last_day";
pub(super) const OPENING_BALANCE: &str = "opening_balance";
pub(super) const CLOSING_BALANCE: &str = "closing_balance";
pub(super) const BALANCE_DATE: &str = "balance_date";
pub(super) const CURRENCY: &str = "currency";
pub(super) const READ_AGAIN: &str = "read_again";
pub(super) const EXPORT_FOLDER: &str = "folder";

pub(super) fn confirmation_question(confirmation: Confirmation) -> String {
    format!("confirm_{}", confirmation.code())
}
