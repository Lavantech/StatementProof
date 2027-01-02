use statementproof_application::EvidenceProblem;

use crate::layout::{Page, Word};
use crate::printed_amount::read_amount;
use crate::printed_date::split_month_from_day;

pub trait TextRecognition: Sync {
    fn recognize(&self, picture: PagePicture) -> Result<Vec<RecognizedLine>, EvidenceProblem>;
}

pub struct PagePicture {
    pub width: u16,
    pub height: u16,
    pub gray: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RecognizedLine {
    pub bottom: u16,
    pub height: u16,
    pub words: Vec<RecognizedWord>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RecognizedWord {
    pub text: String,
    pub left: u16,
    pub right: u16,
}

fn as_printed(word: String) -> String {
    if let Some((month, day)) = split_month_from_day(&word) {
        return format!("{month} {day}");
    }
    with_a_decimal_point(&word).unwrap_or(word)
}

fn with_a_decimal_point(word: &str) -> Option<String> {
    let (units, cents) = word.rsplit_once([',', ':', ';', '·'])?;
    let amount = format!("{units}.{cents}");
    read_amount(&amount).is_some().then_some(amount)
}

pub(crate) fn page_of(number: usize, lines: Vec<RecognizedLine>) -> Page {
    let words = lines.into_iter().flat_map(|line| {
        line.words.into_iter().map(move |word| Word {
            text: as_printed(word.text),
            left: word.left.into(),
            right: word.right.into(),
            baseline: u16::MAX.saturating_sub(line.bottom).into(),
            size: line.height.into(),
        })
    });
    Page::new(number, words.collect())
}
