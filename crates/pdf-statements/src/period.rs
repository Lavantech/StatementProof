use statementproof_application::Evidence;
use statementproof_domain::{Date, DateOrder, StatementPeriod, establish_date_order};

use crate::labels::{Reading, read_labelled, settle};
use crate::layout::Page;
use crate::printed_date::{PrintedDate, full_numeric_date, read_date};

const LABELS: &[&str] = &[
    "statement period",
    "statement period from",
    "statement dates",
    "statement from",
    "billing period",
    "billing cycle",
    "opening/closing date",
    "period covered",
    "this statement covers",
    "period",
];

const FIRST_DAY: &[&str] = &["opening date"];
const LAST_DAY: &[&str] = &["closing date"];

pub(crate) struct PrintedPeriod {
    pub(crate) evidence: Evidence<StatementPeriod>,
    pub(crate) orders: Vec<DateOrder>,
}

pub(crate) fn find_period(pages: &[Page]) -> PrintedPeriod {
    let possible = possible_orders(pages);
    let fitting: Vec<(DateOrder, Vec<Reading<StatementPeriod>>)> = possible
        .iter()
        .map(|order| (*order, periods_in(pages, *order)))
        .filter(|(_, periods)| !periods.is_empty())
        .collect();
    let orders = if fitting.is_empty() {
        possible
    } else {
        fitting.iter().map(|(order, _)| *order).collect()
    };
    let periods = fitting
        .into_iter()
        .flat_map(|(_, periods)| periods)
        .collect();
    PrintedPeriod {
        evidence: settle([periods]),
        orders,
    }
}

fn possible_orders(pages: &[Page]) -> Vec<DateOrder> {
    let dates: Vec<String> = pages
        .iter()
        .flat_map(Page::segments)
        .flat_map(|segment| range_words(&segment.text))
        .filter_map(|word| full_numeric_date(&word))
        .collect();
    if dates.is_empty() {
        return vec![DateOrder::MonthFirst, DateOrder::DayFirst];
    }
    establish_date_order(dates.iter().map(String::as_str)).map_or_else(
        || vec![DateOrder::MonthFirst, DateOrder::DayFirst],
        |order| vec![order],
    )
}

fn periods_in(pages: &[Page], order: DateOrder) -> Vec<Reading<StatementPeriod>> {
    let labelled = read_labelled(pages, LABELS, |text| read_range(text, order, false));
    if !labelled.is_empty() {
        return labelled;
    }
    let between_dates = periods_between_dates(pages, order);
    if !between_dates.is_empty() {
        return between_dates;
    }
    pages
        .iter()
        .flat_map(|page| page.segments().map(move |segment| (page.number, segment)))
        .filter_map(|(page, segment)| Some((page, read_range(&segment.text, order, true)?)))
        .collect()
}

fn periods_between_dates(pages: &[Page], order: DateOrder) -> Vec<Reading<StatementPeriod>> {
    let days = |labels| read_labelled(pages, labels, |text| read_day(text, order));
    days(FIRST_DAY)
        .into_iter()
        .zip(days(LAST_DAY))
        .filter_map(|((page, first), (_, last))| Some((page, StatementPeriod::new(first, last)?)))
        .collect()
}

fn read_day(text: &str, order: DateOrder) -> Option<Date> {
    let words: Vec<&str> = text.split_whitespace().collect();
    match read_date(&words, order)? {
        (PrintedDate::Full(date), []) => Some(date),
        _ => None,
    }
}

fn read_range(text: &str, order: DateOrder, nothing_else: bool) -> Option<StatementPeriod> {
    let words = range_words(text);
    let words: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .skip_while(|word| matches!(word.to_lowercase().as_str(), "from" | "for" | "of" | "the"))
        .collect();
    let (first, rest) = read_date(&words, order)?;
    let (separator, rest) = rest.split_first()?;
    if !matches!(
        separator.to_lowercase().as_str(),
        "-" | "to" | "through" | "thru" | "until" | "and"
    ) {
        return None;
    }
    let (last, rest) = read_date(rest, order)?;
    if nothing_else && !rest.is_empty() {
        return None;
    }
    let PrintedDate::Full(last) = last else {
        return None;
    };
    StatementPeriod::new(first.on_or_before(last)?, last)
}

fn range_words(text: &str) -> Vec<String> {
    text.replace(['–', '—'], " - ")
        .split_whitespace()
        .flat_map(|word| match word.split_once('-') {
            Some((first, last)) if word.contains('/') || first.is_empty() || last.is_empty() => {
                vec![first.to_owned(), "-".to_owned(), last.to_owned()]
            }
            _ => vec![word.to_owned()],
        })
        .filter(|word| !word.is_empty())
        .collect()
}
