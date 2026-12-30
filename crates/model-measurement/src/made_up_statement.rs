use statementproof_application::{Direction, StatementField};
use statementproof_pdf_drawing::draw_pages;

const BETWEEN_COLUMNS: &str = "|";

#[derive(Debug, Clone, Copy)]
pub struct MadeUpStatement {
    pub name: &'static str,
    pub contents: Contents,
}

#[derive(Debug, Clone, Copy)]
pub enum Contents {
    Pdf(&'static [&'static [Line]]),
    Csv {
        columns: &'static [(&'static str, Option<StatementField>)],
        rows: &'static str,
    },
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
    })
}

impl MadeUpStatement {
    pub(crate) fn file(&self) -> Vec<u8> {
        match self.contents {
            Contents::Pdf(pages) => {
                let pages: Vec<String> = pages.iter().map(|lines| printed(lines)).collect();
                draw_pages(&pages)
            }
            Contents::Csv { columns, rows } => {
                let names: Vec<&str> = columns.iter().map(|(name, _)| *name).collect();
                format!("{}\n{rows}", names.join(",")).into_bytes()
            }
        }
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
