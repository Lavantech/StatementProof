use std::ops::RangeInclusive;

use iso_currency::{Currency as IsoCurrency, IntoEnumIterator};
use statementproof_domain::Currency;

use crate::left_out::{SEPARATE_SIGNS, named_beside_the_description};
use crate::{BETWEEN_COLUMNS, PrintedPage, ProposedTransaction, UnreadPage};

const NAMES_OF_AN_EXCHANGE_RATE: [&str; 2] = ["exchange rate", "taux de change"];
const SEPARATORS_IN_A_NUMBER: [char; 2] = ['.', ','];

struct ForeignAmount {
    line: usize,
    amount: String,
    currency: String,
    is_clear: bool,
}

pub(crate) struct Completed {
    pub(crate) proposal: ProposedTransaction,
    pub(crate) is_ambiguous: bool,
}

pub(crate) fn complete_foreign_details(
    proposal: &ProposedTransaction,
    free_lines_below: &RangeInclusive<usize>,
    unread: &UnreadPage<'_>,
) -> Completed {
    let lines = proposal.first_line..=*free_lines_below.end();
    let mut completed = proposal.clone();
    let mut is_ambiguous = false;
    if proposal.foreign.amount.is_none() {
        let amounts = foreign_amounts(proposal, unread, &lines);
        match amounts.as_slice() {
            [found]
                if found.is_clear
                    && !could_be_the_own_currency(&found.currency, unread.currency) =>
            {
                completed.foreign.amount = Some(found.amount.clone());
                completed.foreign.currency = Some(found.currency.clone());
                completed.last_line = completed.last_line.max(found.line);
            }
            [] => {}
            _ => is_ambiguous = true,
        }
    }
    if proposal.foreign.exchange_rate.is_none() {
        let rates = exchange_rates(&completed, unread.page, &lines);
        match rates.as_slice() {
            [(line, rate)] => {
                completed.foreign.exchange_rate = Some((*rate).to_owned());
                completed.last_line = completed.last_line.max(*line);
            }
            [] => {}
            _ => is_ambiguous = true,
        }
    }
    Completed {
        proposal: completed,
        is_ambiguous,
    }
}

pub(crate) fn names_an_exchange_rate(line: &str) -> bool {
    let line = line.to_lowercase();
    NAMES_OF_AN_EXCHANGE_RATE
        .iter()
        .any(|name| line.contains(name))
}

fn could_be_the_own_currency(name: &str, own: Option<Currency>) -> bool {
    own.is_none() && Currency::from_code(name).is_ok()
}

fn foreign_amounts(
    proposal: &ProposedTransaction,
    unread: &UnreadPage<'_>,
    lines: &RangeInclusive<usize>,
) -> Vec<ForeignAmount> {
    let named = named_beside_the_description(proposal);
    let is_own = |word: &str| unread.currency.is_some_and(|own| own.code() == word);
    let is_free_number = |word: &str| is_a_number(word) && !is_named(word, &named);
    let is_a_code = |word: &str| IsoCurrency::from_code(word).is_some() && !is_own(word);
    let mut found: Vec<ForeignAmount> = Vec::new();
    let mut add = |line, amount: &str, currency: String, is_clear| {
        let is_known = found
            .iter()
            .any(|known| known.amount == amount && known.currency == currency);
        if !is_known {
            found.push(ForeignAmount {
                line,
                amount: amount.to_owned(),
                currency,
                is_clear,
            });
        }
    };
    for number in lines.clone() {
        let Some(line) = line_at(unread.page, number) else {
            continue;
        };
        let words: Vec<&str> = line.split_whitespace().collect();
        for (position, code) in words.iter().enumerate().filter(|(_, word)| is_a_code(word)) {
            let before = position.checked_sub(1).and_then(|before| words.get(before));
            let after = position.checked_add(1).and_then(|after| words.get(after));
            let amount = [before, after]
                .into_iter()
                .flatten()
                .find(|word| is_free_number(word));
            if let Some(amount) = amount {
                let fills_a_column = line.split(BETWEEN_COLUMNS).any(|column| {
                    column == format!("{amount} {code}") || column == format!("{code} {amount}")
                });
                let is_clear = fills_a_column || amount.contains(SEPARATORS_IN_A_NUMBER);
                add(number, amount, (*code).to_owned(), is_clear);
            }
        }
        let below = number
            .checked_add(1)
            .filter(|below| lines.contains(below))
            .and_then(|below| line_at(unread.page, below))
            .and_then(|below| below.trim_start().split(BETWEEN_COLUMNS).next())
            .unwrap_or_default();
        for column in line.split(BETWEEN_COLUMNS) {
            let words: Vec<&str> = column.split_whitespace().collect();
            for (position, amount) in (1..).zip(&words) {
                if !amount.contains(SEPARATORS_IN_A_NUMBER) || !is_free_number(amount) {
                    continue;
                }
                let after = words.get(position..).unwrap_or_default();
                let goes_on_below = after.iter().all(|word| is_a_word(word));
                let rest = below.split_whitespace().filter(|_| goes_on_below);
                let Some(name) = name_of_a_currency(after.iter().copied().chain(rest)) else {
                    continue;
                };
                let is_wrapped = name.split(' ').count() > after.len();
                add(number.saturating_add(is_wrapped.into()), amount, name, true);
            }
        }
    }
    found
}

fn name_of_a_currency<'a>(words: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut name = String::new();
    let mut before = "";
    for word in words.take_while(|word| is_a_word(word)) {
        name.push_str(if name.is_empty() { "" } else { " " });
        name.push_str(word);
        let is_the_end = ends_the_name_of_a_currency(word)
            || ends_the_name_of_a_currency(&format!("{before}{word}"));
        if is_the_end {
            return Some(name);
        }
        before = word;
    }
    None
}

fn ends_the_name_of_a_currency(word: &str) -> bool {
    let word = without_accents(word);
    IsoCurrency::iter().any(|currency| {
        let last = currency.name().split_whitespace().last();
        last.is_some_and(|last| without_accents(last) == word)
    })
}

fn without_accents(word: &str) -> String {
    let lowercase = word.to_lowercase();
    let letters = lowercase.chars().map(|letter| match letter {
        'đ' => 'd',
        'ł' => 'l',
        'í' => 'i',
        'ó' | 'ồ' => 'o',
        other => other,
    });
    letters.collect()
}

fn exchange_rates<'a>(
    proposal: &ProposedTransaction,
    page: &'a PrintedPage,
    lines: &RangeInclusive<usize>,
) -> Vec<(usize, &'a str)> {
    let named = named_beside_the_description(proposal);
    lines
        .clone()
        .filter_map(|number| Some((number, line_at(page, number)?)))
        .filter(|(_, line)| names_an_exchange_rate(line))
        .flat_map(|(number, line)| line.split_whitespace().map(move |word| (number, word)))
        .filter(|(_, word)| is_a_number(word) && !is_named(word, &named))
        .collect()
}

fn line_at(page: &PrintedPage, number: usize) -> Option<&str> {
    page.lines.get(number.checked_sub(1)?).map(String::as_str)
}

fn is_named(word: &str, named: &[&str]) -> bool {
    named
        .iter()
        .any(|text| text.split_whitespace().any(|part| part == word))
}

fn is_a_number(word: &str) -> bool {
    word.contains(|letter: char| letter.is_ascii_digit())
        && word
            .chars()
            .all(|letter| letter.is_ascii_digit() || SEPARATORS_IN_A_NUMBER.contains(&letter))
}

fn is_a_word(word: &str) -> bool {
    word.chars().all(char::is_alphabetic) && !SEPARATE_SIGNS.contains(&word)
}
