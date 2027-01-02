use schemars::JsonSchema;
use serde::Deserialize;
use statementproof_application::ProposedTransaction;
use statementproof_domain::{ForeignDetails, TransactionKind};
use statementproof_local_workspace::PageReading;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReadRequest {
    #[schemars(description = "The same folder as in the call that returned pages_to_read.")]
    pub(crate) folder: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "What you read on the pages of the last result. Left out in the first call."
    )]
    pub(crate) readings: Vec<WrittenReading>,
    #[serde(default)]
    #[schemars(
        description = "The pages whose lines you looked at yourself and still cannot read. Each \
            one stops its statement until the user deals with it by hand. Never name a page \
            only because a program you wrote does not fit it: read that page yourself."
    )]
    pub(crate) cannot_read: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct WrittenReading {
    #[schemars(description = "The page as named in the result.")]
    page: String,
    #[schemars(
        description = "Every transaction of the page, in its order. Empty when the page has none."
    )]
    transactions: Vec<WrittenTransaction>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct WrittenTransaction {
    #[schemars(description = "The number of the first line it is printed on.")]
    first_line: usize,
    #[schemars(
        description = "The number of the last line it is printed on. Lines with a foreign amount \
            or an exchange rate belong to it."
    )]
    last_line: usize,
    #[schemars(
        description = "The date it was made, exactly as printed. Also the only date, when the \
            page does not say which one it is. Leave it out when only a posting date is printed."
    )]
    transaction_date: Option<String>,
    #[schemars(
        description = "The date it was posted, exactly as printed. Leave it out when it is not \
            printed."
    )]
    posting_date: Option<String>,
    #[schemars(
        description = "All words and codes of the description, in the same order, without dates, \
            amounts, the exchange rate and the columns for the type and the category."
    )]
    description: String,
    #[serde(rename = "type")]
    #[schemars(
        description = "What the transaction is. The page may print it, such as Purchase or Cash \
            advance, or its description may say it. These raise the debt: purchase, \
            cash_advance, interest, fee, and other_charge when it is none of them. These lower \
            it: payment for money paid to the card, refund for money back from a shop, and \
            other_credit for anything else, such as cash back or a correction. A description of \
            nothing but codes, such as W5 W6, is the name of a shop: a purchase, or a refund \
            when it lowers the debt."
    )]
    kind: WrittenKind,
    #[schemars(
        description = "The spending category that the page prints for it, exactly as printed, \
            such as W5. Not its type. Leave it out when the page prints none."
    )]
    category: Option<String>,
    #[schemars(
        description = "The amount in the currency of the statement with its sign, exactly as \
            printed, such as A7 or -A7. Of a foreign purchase, the converted amount."
    )]
    amount: String,
    #[schemars(
        description = "Of a purchase or refund in another currency, the amount in that currency, \
            exactly as printed, such as A8. Leave it out when it is not printed."
    )]
    foreign_amount: Option<String>,
    #[schemars(
        description = "That other currency, exactly as printed, such as USD or W9. Leave it out \
            when it is not printed."
    )]
    foreign_currency: Option<String>,
    #[schemars(
        description = "The number of the exchange rate, exactly as printed, such as W10. Leave \
            it out when it is not printed."
    )]
    exchange_rate: Option<String>,
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum WrittenKind {
    Purchase,
    CashAdvance,
    Interest,
    Fee,
    OtherCharge,
    Payment,
    Refund,
    OtherCredit,
}

impl From<WrittenReading> for PageReading {
    fn from(reading: WrittenReading) -> Self {
        let transactions = reading.transactions.into_iter();
        Self {
            page: reading.page,
            transactions: transactions.map(ProposedTransaction::from).collect(),
        }
    }
}

impl From<WrittenTransaction> for ProposedTransaction {
    fn from(written: WrittenTransaction) -> Self {
        Self {
            first_line: written.first_line,
            last_line: written.last_line,
            transaction_date: written.transaction_date,
            posting_date: written.posting_date,
            kind: written.kind.into(),
            description: written.description,
            category: written.category,
            amount: written.amount,
            foreign: ForeignDetails {
                amount: written.foreign_amount,
                currency: written.foreign_currency,
                exchange_rate: written.exchange_rate,
            },
        }
    }
}

impl From<WrittenKind> for TransactionKind {
    fn from(written: WrittenKind) -> Self {
        match written {
            WrittenKind::Purchase => Self::Purchase,
            WrittenKind::CashAdvance => Self::CashAdvance,
            WrittenKind::Interest => Self::Interest,
            WrittenKind::Fee => Self::Fee,
            WrittenKind::OtherCharge => Self::OtherCharge,
            WrittenKind::Payment => Self::Payment,
            WrittenKind::Refund => Self::Refund,
            WrittenKind::OtherCredit => Self::OtherCredit,
        }
    }
}
