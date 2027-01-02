use statementproof_domain::{AmountOwed, Currency, DateOrder};

use crate::currency::take_currency;
use crate::labels::{Reading, read_labelled, starts_with_label};
use crate::layout::Page;
use crate::printed_amount::{MOST_WORDS_IN_AN_AMOUNT, read_amount};
use crate::printed_date::{PrintedDate, read_date};

const OPENING: &[&str] = &[
    "previous balance",
    "your previous balance",
    "previous statement balance",
    "previous account balance",
    "last statement balance",
    "balance from last statement",
    "balance brought forward",
    "opening balance",
    "beginning balance",
    "starting balance",
];
const CLOSING: &[&str] = &[
    "new balance",
    "your new balance",
    "total new balance",
    "new balance total",
    "new statement balance",
    "new account balance",
    "statement balance",
    "closing balance",
    "ending balance",
];

pub(crate) struct PrintedBalance {
    pub(crate) owed: AmountOwed,
    pub(crate) date: Option<PrintedDate>,
    pub(crate) currency: Option<Currency>,
}

pub(crate) fn opening_balances(pages: &[Page], order: DateOrder) -> Vec<Reading<PrintedBalance>> {
    read_labelled(pages, OPENING, |text| read_balance(text, order))
}

pub(crate) fn closing_balances(pages: &[Page], order: DateOrder) -> Vec<Reading<PrintedBalance>> {
    read_labelled(pages, CLOSING, |text| read_balance(text, order))
}

pub(crate) fn is_a_balance(text: &str) -> bool {
    starts_with_label(text, OPENING) || starts_with_label(text, CLOSING)
}

fn read_balance(text: &str, order: DateOrder) -> Option<PrintedBalance> {
    let words: Vec<&str> = text
        .split_whitespace()
        .skip_while(|word| matches!(word.to_lowercase().as_str(), "as" | "of" | "on" | "at"))
        .collect();
    let (date, amount) = match read_date(&words, order) {
        Some((date, rest)) => (Some(date), rest),
        None => (None, words.as_slice()),
    };
    let (currency, amount) = take_currency(amount);
    Some(PrintedBalance {
        owed: AmountOwed::from_cents(read_amount_before_a_label(&amount)?),
        date,
        currency,
    })
}

fn read_amount_before_a_label(words: &[&str]) -> Option<i64> {
    (1..=MOST_WORDS_IN_AN_AMOUNT)
        .rev()
        .filter_map(|length| words.split_at_checked(length))
        .find(|(amount, _)| read_amount(&amount.join(" ")).is_some())
        .filter(|(amount, rest)| match rest.first() {
            None => true,
            Some(label) => label.starts_with(char::is_alphabetic) && !amount.ends_with(&["-"]),
        })
        .and_then(|(amount, _)| read_amount(&amount.join(" ")))
}
