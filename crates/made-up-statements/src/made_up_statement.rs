use statementproof_application::Direction;
use statementproof_domain::ForeignDetails;

use crate::draw_pages;

const BETWEEN_COLUMNS: &str = "|";

#[derive(Debug, Clone, Copy)]
pub struct MadeUpStatement {
    pub name: &'static str,
    pub pages: &'static [&'static [Line]],
}

#[derive(Debug, Clone, Copy)]
pub enum Line {
    Text(&'static str),
    Entry(KnownTransaction),
}

#[derive(Debug, Clone, Copy)]
pub struct KnownTransaction {
    pub dates: &'static [&'static str],
    pub description: &'static str,
    pub amount: &'static str,
    pub direction: Direction,
    pub foreign: Option<KnownForeignDetails>,
}

#[derive(Debug, Clone, Copy)]
pub struct KnownForeignDetails {
    pub amount: &'static str,
    pub currency: &'static str,
    pub exchange_rate: &'static str,
}

pub(crate) const fn charge(
    dates: &'static [&'static str],
    description: &'static str,
    amount: &'static str,
) -> Line {
    Line::Entry(KnownTransaction {
        dates,
        description,
        amount,
        direction: Direction::IncreasesDebt,
        foreign: None,
    })
}

pub(crate) const fn foreign_charge(
    dates: &'static [&'static str],
    description: &'static str,
    amount: &'static str,
    foreign: KnownForeignDetails,
) -> Line {
    Line::Entry(KnownTransaction {
        dates,
        description,
        amount,
        direction: Direction::IncreasesDebt,
        foreign: Some(foreign),
    })
}

pub(crate) const fn credit(
    dates: &'static [&'static str],
    description: &'static str,
    amount: &'static str,
) -> Line {
    Line::Entry(KnownTransaction {
        dates,
        description,
        amount,
        direction: Direction::ReducesDebt,
        foreign: None,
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
    pub fn foreign_details(&self) -> ForeignDetails {
        self.foreign
            .map_or_else(ForeignDetails::default, |known| ForeignDetails {
                amount: Some(known.amount.to_owned()),
                currency: Some(known.currency.to_owned()),
                exchange_rate: Some(known.exchange_rate.to_owned()),
            })
    }
}

fn printed(lines: &[Line]) -> String {
    let lines: Vec<String> = lines.iter().map(Line::printed).collect();
    lines.join("\n")
}

impl Line {
    fn printed(&self) -> String {
        match self {
            Self::Text(text) => (*text).to_owned(),
            Self::Entry(entry) => [entry.dates, &[entry.description, entry.amount]]
                .concat()
                .join(BETWEEN_COLUMNS),
        }
    }
}
