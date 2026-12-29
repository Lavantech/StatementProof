use statementproof_application::{MatchedColumn, StatementField};
use statementproof_domain::Currency;

const TRANSACTION_ID: &[&str] = &[
    "transaction id",
    "fitid",
    "transaction number",
    "transaction no",
    "transaction reference number",
    "reference number",
    "reference no",
    "ref number",
    "ref no",
];
const TRANSACTION_DATE: &[&str] = &[
    "transaction date",
    "trans date",
    "date of transaction",
    "purchase date",
];
const POSTING_DATE: &[&str] = &[
    "post date",
    "posting date",
    "posted date",
    "date posted",
    "booking date",
    "settlement date",
    "date processed",
    "processed date",
];
const DESCRIPTION: &[&str] = &[
    "description",
    "transaction description",
    "details",
    "transaction details",
    "description 1",
    "payee",
    "merchant",
    "merchant name",
    "narrative",
    "name",
    "memo",
];
const TYPE: &[&str] = &["type", "transaction type", "type of transaction"];
const AMOUNT: &[&str] = &["amount", "transaction amount", "billing amount"];
const DEBIT: &[&str] = &[
    "debit",
    "debits",
    "debit amount",
    "withdrawal",
    "withdrawals",
    "money out",
    "paid out",
];
const CREDIT: &[&str] = &[
    "credit",
    "credits",
    "credit amount",
    "deposit",
    "deposits",
    "money in",
    "paid in",
];
const CURRENCY: &[&str] = &["currency", "currency code"];
const PLAIN_DATE: &str = "date";

pub(crate) struct ColumnNames {
    names: Vec<ColumnName>,
}

pub(crate) struct MoreThanOne;

struct ColumnName {
    text: String,
    currency: Option<Currency>,
}

impl ColumnNames {
    pub(crate) fn printed(names: &[&str]) -> Self {
        Self {
            names: names.iter().copied().map(ColumnName::new).collect(),
        }
    }

    pub(crate) fn matched(columns: &[MatchedColumn]) -> Self {
        let names = columns.iter().map(|column| ColumnName {
            text: column
                .field
                .and_then(|field| names_of(field).first())
                .copied()
                .unwrap_or_default()
                .to_owned(),
            currency: ColumnName::new(&column.name).currency,
        });
        Self {
            names: names.collect(),
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.names.len()
    }

    pub(crate) fn currency_of(&self, column: usize) -> Option<Currency> {
        self.names.get(column)?.currency
    }

    pub(crate) fn all(&self, field: StatementField) -> Vec<usize> {
        self.positions(names_of(field)).collect()
    }

    pub(crate) fn only(&self, field: StatementField) -> Result<Option<usize>, MoreThanOne> {
        self.only_one_of(names_of(field))
    }

    pub(crate) fn only_plain_date(&self) -> Result<Option<usize>, MoreThanOne> {
        self.only_one_of(&[PLAIN_DATE])
    }

    pub(crate) fn best(&self, field: StatementField) -> Option<usize> {
        names_of(field)
            .iter()
            .find_map(|name| self.positions(&[name]).next())
    }

    fn only_one_of(&self, choices: &[&str]) -> Result<Option<usize>, MoreThanOne> {
        let mut found = self.positions(choices);
        let first = found.next();
        match found.next() {
            Some(_) => Err(MoreThanOne),
            None => Ok(first),
        }
    }

    fn positions(&self, choices: &[&str]) -> impl Iterator<Item = usize> {
        self.names
            .iter()
            .enumerate()
            .filter(|(_, name)| choices.contains(&name.text.as_str()))
            .map(|(position, _)| position)
    }
}

impl ColumnName {
    fn new(name: &str) -> Self {
        let lowercase = name.to_lowercase();
        let mut currency = None;
        let words: Vec<&str> = lowercase
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .filter(|word| match Currency::from_code(&word.to_uppercase()) {
                Ok(found) => {
                    currency = Some(found);
                    false
                }
                Err(_) => true,
            })
            .collect();
        let text = if words.is_empty() && currency.is_some() {
            "amount".to_owned()
        } else {
            words.join(" ")
        };
        Self { text, currency }
    }
}

fn names_of(field: StatementField) -> &'static [&'static str] {
    match field {
        StatementField::TransactionId => TRANSACTION_ID,
        StatementField::TransactionDate => TRANSACTION_DATE,
        StatementField::PostingDate => POSTING_DATE,
        StatementField::Description => DESCRIPTION,
        StatementField::Type => TYPE,
        StatementField::Amount => AMOUNT,
        StatementField::Debit => DEBIT,
        StatementField::Credit => CREDIT,
        StatementField::Currency => CURRENCY,
    }
}
