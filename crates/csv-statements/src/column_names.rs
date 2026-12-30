use statementproof_application::{MatchedColumn, StatementField};
use statementproof_domain::Currency;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::known_names::{PLAIN_DATE, names_of};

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
        let without_accents = name
            .nfd()
            .filter(|character| !is_combining_mark(*character));
        let lowercase = without_accents.collect::<String>().to_lowercase();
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
