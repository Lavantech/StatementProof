use jiff::ToSpan;
use statementproof_application::{PrintedDates, StatementEntry};
use statementproof_domain::{Date, DateOrder, StatementPeriod};

use crate::balances::is_a_balance;
use crate::layout::{Line, Page};
use crate::printed_amount::{MOST_WORDS_IN_AN_AMOUNT, read_amount};
use crate::printed_date::{PrintedDate, read_date};

const MOST_WORDS_IN_A_DATE_WITHOUT_A_YEAR: usize = 2;
const LONGEST_POSTING_DELAY_IN_DAYS: i32 = 120;

pub(crate) fn find_entries(
    pages: &[Page],
    period: Option<StatementPeriod>,
    orders: &[DateOrder],
) -> Vec<StatementEntry> {
    orders
        .iter()
        .map(|order| entries_in(pages, period, *order))
        .reduce(|first, second| match first.len().cmp(&second.len()) {
            std::cmp::Ordering::Greater => first,
            std::cmp::Ordering::Less => second,
            std::cmp::Ordering::Equal => keep_agreed_dates(first, &second),
        })
        .unwrap_or_default()
}

fn keep_agreed_dates(
    mut entries: Vec<StatementEntry>,
    other: &[StatementEntry],
) -> Vec<StatementEntry> {
    for (entry, other) in entries.iter_mut().zip(other) {
        if entry.dates != other.dates {
            entry.dates = PrintedDates::Unclear;
        }
    }
    entries
}

fn entries_in(
    pages: &[Page],
    period: Option<StatementPeriod>,
    order: DateOrder,
) -> Vec<StatementEntry> {
    pages
        .iter()
        .flat_map(|page| page.lines.iter().map(move |line| (page.number, line)))
        .filter_map(|(page, line)| read_entry(page, line, period, order))
        .collect()
}

fn read_entry(
    page: usize,
    line: &Line,
    period: Option<StatementPeriod>,
    order: DateOrder,
) -> Option<StatementEntry> {
    let words = line.words();
    let (first, second, rest) =
        read_dates(&words, order).or_else(|| read_dates_after_a_reference(&words, order))?;
    let (description, printed_cents) = split_amount(rest)?;
    if is_a_balance(&description.join(" ")) {
        return None;
    }
    let dates = match period {
        Some(period) => {
            let first = date_near(first, period)?;
            match second {
                Some(second) => PrintedDates::Two(first, date_near(second, period)?),
                None => PrintedDates::One(first),
            }
        }
        None => match (first, second) {
            (PrintedDate::Full(first), Some(PrintedDate::Full(second))) => {
                PrintedDates::Two(first, second)
            }
            (PrintedDate::Full(first), None) => PrintedDates::One(first),
            _ => PrintedDates::Unclear,
        },
    };
    Some(StatementEntry {
        page,
        line: line.number,
        dates,
        printed_cents,
    })
}

type LeadingDates<'a, 'b> = (PrintedDate, Option<PrintedDate>, &'a [&'b str]);

fn read_dates<'a, 'b>(words: &'a [&'b str], order: DateOrder) -> Option<LeadingDates<'a, 'b>> {
    let (first, rest) = read_date(words, order)?;
    let second = match first {
        PrintedDate::Full(_) => read_date(rest, order),
        PrintedDate::MonthAndDay { .. } => read_date_without_a_year(rest, order),
    };
    Some(match second {
        Some((second, rest)) => (first, Some(second), rest),
        None => (first, None, rest),
    })
}

fn read_date_without_a_year<'a, 'b>(
    words: &'a [&'b str],
    order: DateOrder,
) -> Option<(PrintedDate, &'a [&'b str])> {
    let (date_words, _) = words.split_at_checked(MOST_WORDS_IN_A_DATE_WITHOUT_A_YEAR)?;
    let (date, not_used) = read_date(date_words, order)?;
    let used = date_words.len().checked_sub(not_used.len())?;
    Some((date, words.get(used..)?))
}

fn read_dates_after_a_reference<'a, 'b>(
    words: &'a [&'b str],
    order: DateOrder,
) -> Option<LeadingDates<'a, 'b>> {
    let (reference, rest) = words.split_first()?;
    let is_a_reference = reference.contains(|c: char| c.is_ascii_digit())
        && reference.chars().all(|c| c.is_ascii_alphanumeric());
    read_dates(rest, order).filter(|(_, second, rest)| {
        is_a_reference && second.is_some() && rest.iter().any(|word| is_a_word(word))
    })
}

fn is_a_word(word: &str) -> bool {
    word.contains(char::is_alphabetic)
}

fn split_amount<'a, 'b>(words: &'a [&'b str]) -> Option<(&'a [&'b str], i64)> {
    (1..=MOST_WORDS_IN_AN_AMOUNT)
        .rev()
        .filter_map(|length| words.split_at_checked(words.len().checked_sub(length)?))
        .find_map(|(description, amount)| Some((description, read_amount(&amount.join(" "))?)))
}

pub(crate) fn date_near(date: PrintedDate, period: StatementPeriod) -> Option<Date> {
    let earliest = period
        .first()
        .checked_sub(LONGEST_POSTING_DELAY_IN_DAYS.days())
        .ok()?;
    date.on_or_before(period.last())
        .filter(|date| (earliest..=period.last()).contains(date))
}
