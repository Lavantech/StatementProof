use std::fmt;
use std::ops::RangeInclusive;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrintedText {
    pub pages: Vec<PrintedPage>,
    pub date_orders: Vec<DateOrder>,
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

impl fmt::Debug for PrintedPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PrintedPage")
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}
