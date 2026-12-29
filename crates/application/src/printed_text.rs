use std::fmt;
use std::ops::RangeInclusive;

use crate::DateOrder;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrintedText {
    pub pages: Vec<PrintedPage>,
    pub date_orders: Vec<DateOrder>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PrintedPage {
    pub number: usize,
    pub lines: Vec<String>,
}

impl PrintedPage {
    pub(crate) fn places_of(&self, text: &str, lines: &RangeInclusive<usize>) -> Vec<usize> {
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
            .map(|(place, _)| place)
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
