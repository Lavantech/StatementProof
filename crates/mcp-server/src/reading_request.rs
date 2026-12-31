use schemars::JsonSchema;
use serde::Deserialize;
use statementproof_application::{Direction, ProposedTransaction};
use statementproof_local_processor::PageReading;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReadRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    pub(crate) workspace: Option<String>,
    #[schemars(description = "The same folder as in the call that returned pages_to_read.")]
    pub(crate) folder: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "What you read on the pages of the last result. Left out in the first call."
    )]
    pub(crate) readings: Vec<WrittenReading>,
    #[serde(default)]
    #[schemars(
        description = "The pages you cannot read. The user is asked about their PDFs, and the \
            other PDFs go on."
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
    #[schemars(description = "The number of the last line it is printed on.")]
    last_line: usize,
    #[schemars(
        description = "The date it was made, exactly as printed. Also the only date, when the \
            page does not say which one it is. Null when only a posting date is printed."
    )]
    transaction_date: Option<String>,
    #[schemars(
        description = "The date it was posted, exactly as printed. Null when it is not printed."
    )]
    posting_date: Option<String>,
    #[schemars(
        description = "All words and codes of the description, in the same order, without dates \
            and the amount."
    )]
    description: String,
    #[schemars(
        description = "The amount in the currency of the statement with its sign, exactly as \
            printed, such as A7 or -A7. Of a foreign purchase, the converted amount."
    )]
    amount: String,
    #[schemars(
        description = "increases_debt for a purchase, cash advance, fee or interest. \
            reduces_debt for a payment, refund or credit."
    )]
    direction: WrittenDirection,
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum WrittenDirection {
    IncreasesDebt,
    ReducesDebt,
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
            description: written.description,
            amount: written.amount,
            direction: match written.direction {
                WrittenDirection::IncreasesDebt => Direction::IncreasesDebt,
                WrittenDirection::ReducesDebt => Direction::ReducesDebt,
            },
        }
    }
}
