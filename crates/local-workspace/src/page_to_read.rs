use statementproof_application::{Misread, Misreading, Mistake, ProposedTransaction, UnreadPage};
use statementproof_domain::Fingerprint;
use statementproof_hidden_pages::HiddenPage;

const PDF_DIGITS_IN_AN_ID: usize = 16;
const MOST_CHARACTERS_AT_ONCE: usize = 12_000;

pub struct PageReading {
    pub page: String,
    pub transactions: Vec<ProposedTransaction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageToRead {
    pub page: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageMistake {
    pub page: Option<String>,
    pub transaction: Option<usize>,
    pub line: Option<usize>,
    pub mistake: Mistake,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadingProgress {
    pub accepted: usize,
    pub unknown_pages: Vec<String>,
    pub mistakes: Vec<PageMistake>,
    pub pages: Vec<PageToRead>,
    pub pages_left: usize,
}

impl ReadingProgress {
    pub(crate) fn add_mistakes(&mut self, pdf: Fingerprint, misreadings: Vec<Misreading>) {
        let mistakes = misreadings.into_iter();
        self.mistakes
            .extend(mistakes.map(|misreading| PageMistake::new(pdf, misreading)));
    }
}

impl PageMistake {
    fn new(pdf: Fingerprint, misreading: Misreading) -> Self {
        let (page, transaction, line) = match misreading.misread {
            Misread::Transaction { page, position } => (Some(page), Some(position), None),
            Misread::Line { page, line } => (Some(page), None, Some(line)),
            Misread::Statement => (None, None, None),
        };
        Self {
            page: page.map(|page| page_id(pdf, page)),
            transaction,
            line,
            mistake: misreading.mistake,
        }
    }
}

pub(crate) fn page_id(pdf: Fingerprint, page: usize) -> String {
    format!("{}-{page}", pdf_id(pdf))
}

pub(crate) fn pdf_id(pdf: Fingerprint) -> String {
    pdf.to_string().chars().take(PDF_DIGITS_IN_AN_ID).collect()
}

pub(crate) fn next_pages(unread: &[UnreadPage<'_>]) -> Vec<PageToRead> {
    let mut pages = Vec::new();
    let mut room = MOST_CHARACTERS_AT_ONCE;
    for unread in unread {
        let lines = HiddenPage::of(unread.page).into_lines();
        let left = room.checked_sub(lines.iter().map(String::len).sum());
        if left.is_none() && !pages.is_empty() {
            break;
        }
        room = left.unwrap_or_default();
        pages.push(PageToRead {
            page: page_id(unread.pdf, unread.page.number),
            lines,
        });
    }
    pages
}
