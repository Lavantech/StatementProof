use std::collections::BTreeSet;

use statementproof_domain::{Date, Transaction};

use crate::{ParsedStatement, PrintedDates, StatementEntry};

#[derive(Clone, Copy)]
pub(crate) struct Row<'a> {
    pub(crate) line: u64,
    pub(crate) transaction: &'a Transaction,
}

#[derive(Default)]
pub(crate) struct Matching<'a> {
    pub(crate) pairs: Vec<(Row<'a>, &'a StatementEntry)>,
    pub(crate) unmatched_rows: Vec<Row<'a>>,
    pub(crate) unmatched_entries: Vec<&'a StatementEntry>,
}

#[derive(Clone, Copy)]
enum PrintedSign {
    ChargesPositive,
    ChargesNegative,
    NeverPrinted,
}

#[derive(Clone, Copy)]
enum SingleDate {
    Posted,
    Transacted,
}

pub(crate) fn readable_rows(statement: &ParsedStatement) -> Vec<Row<'_>> {
    statement
        .rows
        .iter()
        .filter_map(|row| {
            let transaction = row.outcome.as_ref().ok()?;
            Some(Row {
                line: row.line,
                transaction,
            })
        })
        .collect()
}

pub(crate) fn match_entries<'a>(rows: &[Row<'a>], entries: &'a [StatementEntry]) -> Matching<'a> {
    let signs = if entries.iter().any(|entry| entry.printed_cents < 0) {
        vec![PrintedSign::ChargesPositive, PrintedSign::ChargesNegative]
    } else {
        vec![PrintedSign::NeverPrinted]
    };
    signs
        .into_iter()
        .flat_map(|sign| {
            [SingleDate::Posted, SingleDate::Transacted]
                .map(|single_date| match_reading(rows, entries, sign, single_date))
        })
        .min_by_key(|matching| matching.unmatched_rows.len())
        .unwrap_or_default()
}

impl Row<'_> {
    pub(crate) fn posting_date_is_printed_by(&self, entry: &StatementEntry) -> bool {
        match entry.dates {
            PrintedDates::Two(first, second) => {
                self.transaction.posting_date() == Some(first.max(second))
            }
            PrintedDates::One(_) | PrintedDates::Unclear => false,
        }
    }
}

pub(crate) fn count_shared_entries(rows: &[Row<'_>], entries: &[StatementEntry]) -> usize {
    let printed: BTreeSet<u64> = entries
        .iter()
        .map(|entry| entry.printed_cents.unsigned_abs())
        .collect();
    let candidates: Vec<Row<'_>> = rows
        .iter()
        .filter(|row| {
            let customer = row.transaction.customer_amount().cents();
            printed.contains(&customer.unsigned_abs())
        })
        .copied()
        .collect();
    match_entries(&candidates, entries).pairs.len()
}

fn match_reading<'a>(
    rows: &[Row<'a>],
    entries: &'a [StatementEntry],
    sign: PrintedSign,
    single_date: SingleDate,
) -> Matching<'a> {
    let mut most_specific_first: Vec<&StatementEntry> = entries.iter().collect();
    most_specific_first.sort_by_key(|entry| match entry.dates {
        PrintedDates::Two(..) => 0,
        PrintedDates::One(_) => 1,
        PrintedDates::Unclear => 2,
    });
    let mut matching = Matching {
        unmatched_rows: rows.to_vec(),
        ..Matching::default()
    };
    for entry in most_specific_first {
        let position = matching.unmatched_rows.iter().position(|row| {
            amounts_agree(row.transaction, entry, sign)
                && dates_agree(row.transaction, entry.dates, single_date)
        });
        match position {
            Some(position) => {
                let row = matching.unmatched_rows.remove(position);
                matching.pairs.push((row, entry));
            }
            None => matching.unmatched_entries.push(entry),
        }
    }
    matching
        .unmatched_entries
        .sort_by_key(|entry| (entry.page, entry.line));
    matching
}

fn amounts_agree(transaction: &Transaction, entry: &StatementEntry, sign: PrintedSign) -> bool {
    let customer = transaction.customer_amount().cents();
    match sign {
        PrintedSign::ChargesPositive => customer.checked_neg() == Some(entry.printed_cents),
        PrintedSign::ChargesNegative => customer == entry.printed_cents,
        PrintedSign::NeverPrinted => customer.unsigned_abs() == entry.printed_cents.unsigned_abs(),
    }
}

fn dates_agree(transaction: &Transaction, printed: PrintedDates, single_date: SingleDate) -> bool {
    let transacted = transaction.transaction_date();
    let posted = transaction.posting_date();
    match (printed, single_date) {
        (PrintedDates::Unclear, _) => true,
        (PrintedDates::One(date), SingleDate::Posted) => posted.or(transacted) == Some(date),
        (PrintedDates::One(date), SingleDate::Transacted) => transacted.or(posted) == Some(date),
        (PrintedDates::Two(first, second), _) => {
            let earlier: Option<Date> = Some(first.min(second));
            let later = Some(first.max(second));
            match (transacted, posted, single_date) {
                (Some(_), Some(_), _) => transacted == earlier && posted == later,
                (None, Some(_), SingleDate::Posted) => posted == later,
                (None, Some(_), SingleDate::Transacted) => posted == earlier,
                (_, None, _) => transacted == earlier,
            }
        }
    }
}
