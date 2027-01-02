use std::ops::RangeInclusive;

use statementproof_domain::{Date, DateOrder, parse_date};

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

const YEARS: RangeInclusive<i16> = 1900..=2099;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrintedDate {
    Full(Date),
    MonthAndDay { month: i8, day: i8 },
}

impl PrintedDate {
    pub(crate) fn on_or_before(self, last: Date) -> Option<Date> {
        match self {
            Self::Full(date) => Some(date),
            Self::MonthAndDay { month, day } => [Some(last.year()), last.year().checked_sub(1)]
                .into_iter()
                .flatten()
                .filter_map(|year| Date::new(year, month, day).ok())
                .find(|date| *date <= last),
        }
    }
}

pub(crate) fn read_date<'a, 'b>(
    words: &'a [&'b str],
    order: DateOrder,
) -> Option<(PrintedDate, &'a [&'b str])> {
    let (first, rest) = words.split_first()?;
    if let Some(date) = read_numeric_date(first, order) {
        return Some((date, rest));
    }
    let (second, rest) = rest.split_first()?;
    if let Some(date) = read_month(first).and_then(|month| read_day_and_year(month, second)) {
        return Some((PrintedDate::Full(date), rest));
    }
    let (month, day) = match (read_month(first), read_month(second)) {
        (Some(month), None) => (month, read_day(second)?),
        (None, Some(month)) => (month, read_day(first)?),
        _ => return None,
    };
    if let Some((year, after_year)) = rest.split_first()
        && let Some(year) = read_year(year)
    {
        let date = Date::new(year, month, day).ok()?;
        return Some((PrintedDate::Full(date), after_year));
    }
    Some((PrintedDate::MonthAndDay { month, day }, rest))
}

pub(crate) fn full_numeric_date(word: &str) -> Option<String> {
    let word = word.trim_end_matches(',');
    let separator = word.chars().find(|c| matches!(c, '/' | '-' | '.'))?;
    let parts: Vec<&str> = word.split(separator).collect();
    let [first, second, last] = parts.as_slice() else {
        return None;
    };
    if !parts.iter().all(|part| is_number(part)) {
        return None;
    }
    let century = if first.len() <= 2 && last.len() == 2 {
        "20"
    } else {
        ""
    };
    Some(format!(
        "{first}{separator}{second}{separator}{century}{last}"
    ))
}

fn read_numeric_date(word: &str, order: DateOrder) -> Option<PrintedDate> {
    if let Some(text) = full_numeric_date(word) {
        return parse_date(&text, order).map(PrintedDate::Full);
    }
    let (first, second) = word.split_once(['/', '-'])?;
    let (month, day) = match order {
        DateOrder::MonthFirst => (first, second),
        DateOrder::DayFirst => (second, first),
    };
    let month = read_small_number(month).filter(|month| *month <= 12)?;
    Some(PrintedDate::MonthAndDay {
        month,
        day: read_day(day)?,
    })
}

fn read_day_and_year(month: i8, word: &str) -> Option<Date> {
    let (day, year) = word.split_once('/')?;
    let year = read_year(year).or_else(|| read_year(&format!("20{year}")))?;
    Date::new(year, month, read_day(day)?).ok()
}

fn read_month(word: &str) -> Option<i8> {
    let word = word.trim_end_matches(['.', ',']).to_lowercase();
    if word.len() < 3 {
        return None;
    }
    (1..)
        .zip(MONTHS)
        .find(|(_, month)| month.starts_with(&word))
        .map(|(number, _)| number)
}

pub(crate) fn split_month_from_day(word: &str) -> Option<(&str, &str)> {
    let (month, day) = word.split_at_checked(word.find(|c: char| c.is_ascii_digit())?)?;
    (read_month(month).is_some() && read_day(day).is_some()).then_some((month, day))
}

fn read_day(word: &str) -> Option<i8> {
    read_small_number(word.trim_end_matches(',')).filter(|day| *day <= 31)
}

fn read_year(word: &str) -> Option<i16> {
    let word = word.trim_end_matches(',');
    (word.len() == 4 && is_number(word))
        .then(|| word.parse().ok())
        .flatten()
        .filter(|year| YEARS.contains(year))
}

fn read_small_number(word: &str) -> Option<i8> {
    (word.len() <= 2 && is_number(word))
        .then(|| word.parse().ok())
        .flatten()
        .filter(|number| *number > 0)
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}
