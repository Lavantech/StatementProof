use statementproof_application::Confirmation;

pub(super) const ACCOUNT: &str = "account";
pub(super) const FIRST_DAY: &str = "first_day";
pub(super) const LAST_DAY: &str = "last_day";
pub(super) const OPENING_BALANCE: &str = "opening_balance";
pub(super) const CLOSING_BALANCE: &str = "closing_balance";
pub(super) const BALANCE_DATE: &str = "balance_date";
pub(super) const CURRENCY: &str = "currency";
pub(super) const COLUMN_NAMES: &str = "column_names";
pub(super) const CSV_CURRENCY: &str = "csv_currency";
pub(super) const DATE_ORDER: &str = "date_order";
pub(super) const SOURCE_SIGN: &str = "purchase_sign";
pub(super) const READ_AGAIN: &str = "read_again";
pub(super) const ANSWER_AGAIN: &str = "answer_again";
pub(super) const MONTH_FIRST: &str = "month_first";
pub(super) const DAY_FIRST: &str = "day_first";
pub(super) const PURCHASES_POSITIVE: &str = "positive";
pub(super) const PURCHASES_NEGATIVE: &str = "negative";
pub(super) const NOT_USED: &str = "not_used";

pub(super) fn column_question(position: usize) -> String {
    format!("column_{}", position.saturating_add(1))
}

pub(super) fn confirmation_question(confirmation: Confirmation) -> String {
    format!("confirm_{}", confirmation.code())
}
