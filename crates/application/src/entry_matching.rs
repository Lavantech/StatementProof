use std::collections::BTreeSet;

use syncengine_domain::{Date, Transaction};

use crate::{ParsedStatement, PrintedDates, StatementEntry};

#[derive(Clone, Copy)]
pub(crate) struct Row<'a> {
    pub(crate) line: u64,
    pub(crate) transaction: &'a Transaction,
}

pub(crate) struct Unmatched<'a> {
    pub(crate) rows: Vec<Row<'a>>,
    pub(crate) entries: Vec<&'a StatementEntry>,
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

pub(crate) fn match_entries<'a>(rows: &[Row<'a>], entries: &'a [StatementEntry]) -> Unmatched<'a> {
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
        .min_by_key(|unmatched| unmatched.rows.len())
        .unwrap_or(Unmatched {
            rows: Vec::new(),
            entries: Vec::new(),
        })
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
    let unmatched = match_entries(&candidates, entries).rows.len();
    candidates.len().saturating_sub(unmatched)
}

fn match_reading<'a>(
    rows: &[Row<'a>],
    entries: &'a [StatementEntry],
    sign: PrintedSign,
    single_date: SingleDate,
) -> Unmatched<'a> {
    let mut most_specific_first: Vec<&StatementEntry> = entries.iter().collect();
    most_specific_first.sort_by_key(|entry| match entry.dates {
        PrintedDates::Two(..) => 0,
        PrintedDates::One(_) => 1,
        PrintedDates::Unclear => 2,
    });
    let mut unmatched = Unmatched {
        rows: rows.to_vec(),
        entries: Vec::new(),
    };
    for entry in most_specific_first {
        let matching = unmatched.rows.iter().position(|row| {
            amounts_agree(row.transaction, entry, sign)
                && dates_agree(row.transaction, entry.dates, single_date)
        });
        match matching {
            Some(index) => drop(unmatched.rows.remove(index)),
            None => unmatched.entries.push(entry),
        }
    }
    unmatched
        .entries
        .sort_by_key(|entry| (entry.page, entry.line));
    unmatched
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
    let fits = |date: Option<Date>, printed: Date| date.is_none_or(|date| date == printed);
    match (printed, single_date) {
        (PrintedDates::Unclear, _) => true,
        (PrintedDates::One(date), SingleDate::Posted) => posted.or(transacted) == Some(date),
        (PrintedDates::One(date), SingleDate::Transacted) => transacted.or(posted) == Some(date),
        (PrintedDates::Two(first, second), _) => {
            (fits(transacted, first) && fits(posted, second))
                || (fits(transacted, second) && fits(posted, first))
        }
    }
}
