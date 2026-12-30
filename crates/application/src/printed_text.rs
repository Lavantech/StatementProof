use std::collections::BTreeMap;
use std::fmt;
use std::ops::RangeInclusive;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct PrintedText {
    pub pages: Vec<PrintedPage>,
    pub date_orders: Vec<DateOrder>,
    pub transaction_ids: BTreeMap<(usize, usize), String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateOrder {
    MonthFirst,
    DayFirst,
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
    pub(crate) fn places_of(&self, text: &str, lines: &RangeInclusive<usize>) -> Vec<Place> {
        let wanted: Vec<&str> = text.split_whitespace().collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        let words: Vec<(usize, &str)> = (1..)
            .zip(&self.lines)
            .flat_map(|(line, text)| text.split_whitespace().map(move |word| (line, word)))
            .collect();
        words
            .windows(wanted.len())
            .enumerate()
            .filter(|(_, printed)| {
                printed
                    .iter()
                    .zip(&wanted)
                    .all(|((line, word), wanted)| lines.contains(line) && word == wanted)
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
}

impl fmt::Debug for PrintedText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PrintedText")
            .field("pages", &self.pages)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PrintedPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PrintedPage")
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}
