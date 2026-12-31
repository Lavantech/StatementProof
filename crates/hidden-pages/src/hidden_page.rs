use statementproof_application::{PrintedPage, ProposedTransaction};
use statementproof_domain::ForeignDetails;

use crate::hidden_words::HiddenWords;

pub struct HiddenPage {
    lines: Vec<String>,
    words: HiddenWords,
}

impl HiddenPage {
    #[must_use]
    pub fn of(page: &PrintedPage) -> Self {
        let mut words = HiddenWords::default();
        let lines = (1..)
            .zip(&page.lines)
            .map(|(number, line): (usize, _)| format!("{number}| {}", words.hide(line)))
            .collect();
        Self { lines, words }
    }

    #[must_use]
    pub fn into_lines(self) -> Vec<String> {
        self.lines
    }

    #[must_use]
    pub fn reveal(&self, read: ProposedTransaction) -> ProposedTransaction {
        let reveal = |text: String| self.words.reveal(&text);
        ProposedTransaction {
            transaction_date: read.transaction_date.map(reveal),
            posting_date: read.posting_date.map(reveal),
            description: reveal(read.description),
            category: read.category.map(reveal),
            amount: reveal(read.amount),
            foreign: ForeignDetails {
                amount: read.foreign.amount.map(reveal),
                currency: read.foreign.currency.map(reveal),
                exchange_rate: read.foreign.exchange_rate.map(reveal),
            },
            ..read
        }
    }
}
