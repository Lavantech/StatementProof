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

#[derive(Clone, Copy)]
struct Word<'a> {
    line: usize,
    column: usize,
    text: &'a str,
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
                    .all(|(word, wanted)| word.text == *wanted)
            })
            .filter_map(|(first_word, printed)| {
                Some(Place {
                    line: printed.first()?.line,
                    first_word,
                })
            })
            .collect()
    }

    pub(crate) fn places_around(
        &self,
        text: &str,
        named: &[&str],
        lines: &RangeInclusive<usize>,
    ) -> Vec<Place> {
        let words = self.words_on(lines);
        positions_around(text, &self.positions_of(named, lines), &words)
            .into_iter()
            .filter_map(|positions| {
                let first_word = *positions.first()?;
                Some(Place {
                    line: words.get(first_word)?.line,
                    first_word,
                })
            })
            .collect()
    }

    pub(crate) fn fills_its_columns(
        &self,
        text: &str,
        named: &[&str],
        lines: &RangeInclusive<usize>,
    ) -> bool {
        let words = self.words_on(lines);
        let named = self.positions_of(named, lines);
        let leaves_no_word_beside = |positions: &Vec<usize>| {
            let text = positions.iter().filter_map(|position| words.get(*position));
            let columns: BTreeSet<usize> = text.map(|word| word.column).collect();
            (0..)
                .zip(&words)
                .filter(|(_, word)| columns.contains(&word.column))
                .all(|(position, _)| positions.contains(&position) || named.contains(&position))
        };
        positions_around(text, &named, &words)
            .iter()
            .any(leaves_no_word_beside)
    }

    pub(crate) fn lines_with_other_words(
        &self,
        named: &[&str],
        lines: &RangeInclusive<usize>,
        is_wanted: fn(&str) -> bool,
    ) -> BTreeSet<usize> {
        let named = self.positions_of(named, lines);
        (0..)
            .zip(self.words_on(lines))
            .filter(|(position, word)| !named.contains(position) && is_wanted(word.text))
            .map(|(_, word)| word.line)
            .collect()
    }

    fn positions_of(&self, named: &[&str], lines: &RangeInclusive<usize>) -> BTreeSet<usize> {
        named
            .iter()
            .flat_map(|text| {
                let length = text.split_whitespace().count();
                let places = self.places_of(text, lines).into_iter();
                places.flat_map(move |place| (place.first_word..).take(length))
            })
            .collect()
    }

    fn words_on(&self, lines: &RangeInclusive<usize>) -> Vec<Word<'_>> {
        (0..)
            .zip(self.columns_on(lines))
            .flat_map(|(column, (line, text))| {
                text.split_whitespace()
                    .map(move |text| Word { line, column, text })
            })
            .collect()
    }
}

fn positions_around(text: &str, named: &BTreeSet<usize>, words: &[Word<'_>]) -> Vec<Vec<usize>> {
    let positions_from = |start: usize| {
        let mut printed = (0..).zip(words).skip(start);
        let next = |wanted: &str| {
            let (position, word) = printed
                .find(|(position, word)| word.text == wanted || !named.contains(position))?;
            (word.text == wanted).then_some(position)
        };
        let positions: Vec<usize> = text.split_whitespace().map(next).collect::<Option<_>>()?;
        (positions.first() == Some(&start)).then_some(positions)
    };
    (0..words.len()).filter_map(positions_from).collect()
}

private_debug!(PrintedText { pages });
private_debug!(PrintedPage { number });
