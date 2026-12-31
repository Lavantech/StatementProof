use std::sync::LazyLock;

use crate::statement_words::{WordList, is_number};

static MONTHS: LazyLock<WordList> =
    LazyLock::new(|| WordList::new(include_str!("month_names.txt")));
const LONGEST_MONTH_OR_DAY: usize = 2;
const LENGTH_OF_A_YEAR: usize = 4;
const LENGTH_OF_A_SHORT_YEAR: usize = 2;
const MONTHS_IN_A_YEAR: u8 = 12;
const MOST_DAYS_IN_A_MONTH: u8 = 31;

pub(crate) fn is_a_month(word: &str) -> bool {
    let word = word.trim_matches(|letter: char| !letter.is_alphanumeric());
    MONTHS.has(word)
}

pub(crate) fn is_beside_a_number(before: &[&str], after: &[&str]) -> bool {
    let starts_with_a_digit = |word: &str| word.starts_with(|letter: char| letter.is_ascii_digit());
    words_beside(before, after).any(starts_with_a_digit)
}

pub(crate) fn is_part_of_a_date(before: &[&str], word: &str, after: &[&str]) -> bool {
    let word = without_end_mark(word);
    let parts: Vec<&str> = word.split(['/', '-', '.']).collect();
    match parts.as_slice() {
        [number] => {
            (is_month_or_day(number) && is_a_day_or_a_count(before, after))
                || (is_year(number) && is_beside_a_month(before, after))
        }
        [first, second] => is_month_and_day(first, second) && !word.contains('.'),
        [first, second, third] => {
            (is_month_and_day(first, second) && is_year_in_a_date(third))
                || (is_year_in_a_date(first) && is_month_and_day(second, third))
        }
        _ => false,
    }
}

fn is_a_day_or_a_count(before: &[&str], after: &[&str]) -> bool {
    let any = |matches: fn(&str) -> bool| words_beside(before, after).any(matches);
    any(is_a_month) || !any(is_a_group_of_digits)
}

fn words_beside<'a>(before: &[&'a str], after: &[&'a str]) -> impl Iterator<Item = &'a str> {
    let is_a_word = |word: &&'a str| !word.is_empty();
    let last = before.iter().copied().rfind(is_a_word);
    let next = after.iter().copied().find(is_a_word);
    last.into_iter().chain(next)
}

fn is_beside_a_month(before: &[&str], after: &[&str]) -> bool {
    match before {
        [] | [.., ""] => after.first().copied().is_some_and(is_a_month),
        [.., month, day] if is_month_or_day(without_end_mark(day)) => is_a_month(month),
        [.., month] => is_a_month(month),
    }
}

fn is_month_and_day(first: &str, second: &str) -> bool {
    let is_up_to = |part: &str, most: u8| {
        is_month_or_day(part)
            && part
                .parse()
                .is_ok_and(|number| (1..=most).contains(&number))
    };
    (is_up_to(first, MONTHS_IN_A_YEAR) && is_up_to(second, MOST_DAYS_IN_A_MONTH))
        || (is_up_to(first, MOST_DAYS_IN_A_MONTH) && is_up_to(second, MONTHS_IN_A_YEAR))
}

fn is_year_in_a_date(part: &str) -> bool {
    is_year(part) || (part.len() == LENGTH_OF_A_SHORT_YEAR && is_number(part))
}

fn is_year(part: &str) -> bool {
    part.len() == LENGTH_OF_A_YEAR
        && is_number(part)
        && (part.starts_with("19") || part.starts_with("20"))
}

fn is_month_or_day(part: &str) -> bool {
    (1..=LONGEST_MONTH_OR_DAY).contains(&part.len()) && is_number(part)
}

fn is_a_group_of_digits(word: &str) -> bool {
    let word = without_end_mark(word);
    !word.is_empty() && is_number(word)
}

fn without_end_mark(word: &str) -> &str {
    word.trim_end_matches([',', '.'])
}
