use statementproof_application::Direction;
use statementproof_pdf_drawing::draw_pages;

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
    #[must_use]
    pub fn pdf(&self) -> Vec<u8> {
        let pages: Vec<String> = self.pages.iter().map(|lines| printed(lines)).collect();
        draw_pages(&pages)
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
