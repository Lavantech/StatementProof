use statementproof_domain::{ForeignDetails, TransactionKind};

use crate::draw_pages;

const BETWEEN_COLUMNS: &str = "|";

#[derive(Debug, Clone)]
pub struct MadeUpStatement {
    pub name: String,
    pub pages: Vec<Vec<Line>>,
}

#[derive(Debug, Clone)]
pub enum Line {
    Text(String),
    Entry(KnownTransaction),
}

#[derive(Debug, Clone)]
pub struct KnownTransaction {
    pub dates: Vec<String>,
    pub description: String,
    pub amount: String,
    pub kind: TransactionKind,
    pub foreign: ForeignDetails,
}

pub(crate) fn text(text: impl Into<String>) -> Line {
    Line::Text(text.into())
}

pub(crate) fn entry(
    kind: TransactionKind,
    dates: &[&str],
    description: &str,
    amount: &str,
) -> Line {
    Line::Entry(KnownTransaction {
        dates: dates.iter().copied().map(str::to_owned).collect(),
        description: description.to_owned(),
        amount: amount.to_owned(),
        kind,
        foreign: ForeignDetails::default(),
    })
}

pub(crate) fn purchase(dates: &[&str], description: &str, amount: &str) -> Line {
    entry(TransactionKind::Purchase, dates, description, amount)
}

pub(crate) fn foreign_purchase(
    dates: &[&str],
    description: &str,
    amount: &str,
    (foreign_amount, currency, exchange_rate): (&str, &str, Option<&str>),
) -> Line {
    Line::Entry(KnownTransaction {
        dates: dates.iter().copied().map(str::to_owned).collect(),
        description: description.to_owned(),
        amount: amount.to_owned(),
        kind: TransactionKind::Purchase,
        foreign: ForeignDetails {
            amount: Some(foreign_amount.to_owned()),
            currency: Some(currency.to_owned()),
            exchange_rate: exchange_rate.map(str::to_owned),
        },
    })
}

impl MadeUpStatement {
    #[must_use]
    pub fn pdf(&self) -> Vec<u8> {
        let pages: Vec<String> = self.pages.iter().map(|lines| printed(lines)).collect();
        draw_pages(&pages)
    }
}

impl KnownTransaction {
    #[must_use]
    pub fn is_foreign(&self) -> bool {
        self.foreign != ForeignDetails::default()
    }

    #[must_use]
    pub fn lines_below(&self) -> usize {
        usize::from(self.foreign.exchange_rate.is_some())
    }

    fn foreign_amount_in_the_row(&self) -> Option<String> {
        let ForeignDetails {
            amount: Some(amount),
            currency: Some(currency),
            exchange_rate: None,
        } = &self.foreign
        else {
            return None;
        };
        Some(format!("{amount} {currency}"))
    }
}

fn printed(lines: &[Line]) -> String {
    let lines: Vec<String> = lines.iter().map(Line::printed).collect();
    lines.join("\n")
}

impl Line {
    fn printed(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Entry(entry) => {
                let mut columns = entry.dates.clone();
                columns.push(entry.description.clone());
                columns.extend(entry.foreign_amount_in_the_row());
                columns.push(entry.amount.clone());
                columns.join(BETWEEN_COLUMNS)
            }
        }
    }
}
