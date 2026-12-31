use std::collections::HashSet;
use std::sync::LazyLock;

use statementproof_domain::Currency;

use crate::date_words::{is_a_month, is_beside_a_number, is_part_of_a_date};

static WORDS: LazyLock<WordList> =
    LazyLock::new(|| WordList::new(include_str!("statement_words.txt")));
const DIGITS_OF_CENTS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Meaning {
    PartOfEveryStatement,
    Amount { is_negative: bool },
    Private,
}

pub(crate) struct WordList(HashSet<String>);

impl WordList {
    pub(crate) fn new(words: &str) -> Self {
        let words = words.split_whitespace();
        Self(words.map(str::to_ascii_lowercase).collect())
    }

    pub(crate) fn has(&self, word: &str) -> bool {
        self.0.contains(&word.to_ascii_lowercase())
    }
}

pub(crate) fn meaning_of(before: &[&str], word: &str, after: &[&str]) -> Meaning {
    let is_symbol = !word.contains(char::is_alphanumeric);
    let is_month = is_a_month(word) && is_beside_a_number(before, after);
    if is_symbol || is_month || is_statement_word(word) || is_part_of_a_date(before, word, after) {
        Meaning::PartOfEveryStatement
    } else if is_amount(word) {
        Meaning::Amount {
            is_negative: word.contains(['-', '–', '−', '(']) || word.ends_with("CR"),
        }
    } else {
        Meaning::Private
    }
}

fn is_statement_word(word: &str) -> bool {
    let word = word.trim_matches(|letter: char| !letter.is_alphanumeric());
    let is_known = |part: &str| Currency::from_code(part).is_ok() || WORDS.has(part);
    word.split('/').all(is_known)
}

fn is_amount(word: &str) -> bool {
    let number = word.trim_matches(|letter: char| !letter.is_ascii_digit());
    number
        .rsplit_once(['.', ','])
        .is_some_and(|(whole, cents)| {
            cents.len() == DIGITS_OF_CENTS
                && is_number(cents)
                && whole
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || b".,".contains(&byte))
        })
}

pub(crate) fn is_number(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}
