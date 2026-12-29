use statementproof_application::Evidence;
use statementproof_domain::MaskedAccount;

use crate::labels::{Reading, read_labelled, settle};
use crate::layout::Page;

const ACCOUNT: &[&str] = &["account number", "account no", "account #", "account"];
const CARD: &[&str] = &["card number", "credit card number", "card no", "card"];
const FULL_NUMBER_DIGITS: std::ops::RangeInclusive<usize> = 12..=19;
const FEWEST_MASKED_DIGITS: usize = 4;

pub(crate) fn find_account(pages: &[Page]) -> Evidence<MaskedAccount> {
    settle([
        read_labelled(pages, ACCOUNT, read_labelled_number),
        read_labelled(pages, CARD, read_labelled_number),
        masked_numbers(pages),
    ])
}

fn read_labelled_number(text: &str) -> Option<MaskedAccount> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (number, is_ending) = match words.as_slice() {
        [ending, "in", number, ..] if ending.eq_ignore_ascii_case("ending") => (*number, true),
        _ => ("", false),
    };
    if is_ending {
        return (number.len() == 4)
            .then(|| MaskedAccount::from_printed(number))
            .flatten();
    }
    let number: String = words
        .into_iter()
        .take_while(|word| is_part_of_a_number(word))
        .collect();
    let digits = number.chars().filter(char::is_ascii_digit).count();
    if number.chars().any(is_mask) || FULL_NUMBER_DIGITS.contains(&digits) {
        read_number(&number)
    } else {
        None
    }
}

fn masked_numbers(pages: &[Page]) -> Vec<Reading<MaskedAccount>> {
    let mut found = Vec::new();
    for page in pages {
        for segment in page.segments() {
            let words: Vec<&str> = segment.text.split_whitespace().collect();
            for run in words.split(|word| !is_part_of_a_number(word)) {
                let number = run.concat();
                if number.chars().filter(|c| is_mask(*c)).count() >= FEWEST_MASKED_DIGITS {
                    found.extend(read_number(&number).map(|account| (page.number, account)));
                }
            }
        }
    }
    found
}

fn read_number(number: &str) -> Option<MaskedAccount> {
    let shown_at_the_end = number
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .count();
    (shown_at_the_end >= 4)
        .then(|| MaskedAccount::from_printed(number))
        .flatten()
}

fn is_part_of_a_number(word: &str) -> bool {
    word.chars()
        .all(|c| c.is_ascii_digit() || c == '-' || is_mask(c))
}

fn is_mask(c: char) -> bool {
    matches!(c, '*' | 'x' | 'X' | '•' | '●' | '·' | '#')
}
