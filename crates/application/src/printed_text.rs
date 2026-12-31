use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use statementproof_domain::{DateOrder, private_debug};

pub const BETWEEN_COLUMNS: &str = "  ";

#[derive(Clone, Default, PartialEq, Eq)]
pub struct PrintedText {
    pub pages: Vec<PrintedPage>,
    pub date_orders: Vec<DateOrder>,
    pub transaction_ids: BTreeMap<(usize, usize), String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PrintedPage {
    pub number: usize,
    pub lines: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) line: usize,
    first_word: usize,
}

impl Place {
    pub(crate) fn is_beside(self, other: Self) -> bool {
        self.line.abs_diff(other.line) <= 1
    }
}

impl PrintedText {
    #[must_use]
    pub fn transaction_id(&self, page: usize, lines: &RangeInclusive<usize>) -> Option<&str> {
        let mut on_these_lines = self
            .transaction_ids
            .range((page, *lines.start())..)
            .take_while(|(place, _)| place.0 == page && lines.contains(&place.1));
        let (_, id) = on_these_lines.next()?;
        on_these_lines.next().is_none().then_some(id)
    }
}

impl PrintedPage {
    pub fn columns_on(&self, lines: &RangeInclusive<usize>) -> impl Iterator<Item = (usize, &str)> {
        (1..)
            .zip(&self.lines)
            .filter(|(line, _)| lines.contains(line))
            .flat_map(|(line, text)| {
                text.split(BETWEEN_COLUMNS)
                    .map(move |column| (line, column))
            })
    }

    pub(crate) fn places_of(&self, text: &str, lines: &RangeInclusive<usize>) -> Vec<Place> {
        let wanted: Vec<&str> = text.split_whitespace().collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        self.words_on(lines)
            .windows(wanted.len())
            .enumerate()
            .filter(|(_, printed)| {
                printed
                    .iter()
                    .zip(&wanted)
                    .all(|((_, word), wanted)| word == wanted)
            })
            .filter_map(|(first_word, printed)| {
                let (line, _) = printed.first()?;
                Some(Place {
                    line: *line,
                    first_word,
                })
            })
            .collect()
    }

    pub(crate) fn lines_with_other_words(
        &self,
        named: &[&str],
        lines: &RangeInclusive<usize>,
        is_wanted: fn(&str) -> bool,
    ) -> BTreeSet<usize> {
        let named_words: BTreeSet<usize> = named
            .iter()
            .flat_map(|text| {
                let length = text.split_whitespace().count();
                let places = self.places_of(text, lines).into_iter();
                places.flat_map(move |place| (place.first_word..).take(length))
            })
            .collect();
        (0..)
            .zip(self.words_on(lines))
            .filter(|(position, (_, word))| !named_words.contains(position) && is_wanted(word))
            .map(|(_, (line, _))| line)
            .collect()
    }

    fn words_on(&self, lines: &RangeInclusive<usize>) -> Vec<(usize, &str)> {
        (1..)
            .zip(&self.lines)
            .filter(|(line, _)| lines.contains(line))
            .flat_map(|(line, text)| text.split_whitespace().map(move |word| (line, word)))
            .collect()
    }
}

private_debug!(PrintedText { pages });
private_debug!(PrintedPage { number });
