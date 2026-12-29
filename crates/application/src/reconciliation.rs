use std::collections::BTreeSet;

use syncengine_domain::{AmountOwed, Date, Transaction};

use crate::{Evidence, ParsedStatement, PrintedDates, StatementEntry, StatementEvidence};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementFact {
    Account,
    Period,
    OpeningBalance,
    ClosingBalance,
    BalanceDate,
    Currency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    NotFound(StatementFact),
    Conflicting(StatementFact),
    UnreadRow { line: u64 },
    RowNotOnStatement { line: u64 },
    EntryNotInRows { page: usize, line: usize },
    RowOutsidePeriod { line: u64 },
    CurrencyDiffers { line: u64 },
    BalanceDateOutsidePeriod,
    BalanceChangeDiffers,
}

#[derive(Clone, Copy)]
pub(crate) struct Row<'a> {
    line: u64,
    pub(crate) transaction: &'a Transaction,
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

#[must_use]
pub fn reconcile(statement: &ParsedStatement, evidence: &StatementEvidence) -> Vec<Finding> {
    let mut findings = unusable_facts(evidence);
    let rows = readable_rows(statement);
    findings.extend(
        statement
            .rows
            .iter()
            .filter(|row| row.outcome.is_err())
            .map(|row| Finding::UnreadRow { line: row.line }),
    );
    findings.extend(compare_entries(&rows, &evidence.entries));
    findings.extend(rows_outside_period(&rows, evidence));
    findings.extend(rows_in_another_currency(&rows, evidence));
    findings.extend(compare_balances(&rows, evidence));
    findings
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
    let unmatched = compare_entries(&candidates, entries)
        .iter()
        .filter(|finding| matches!(finding, Finding::RowNotOnStatement { .. }))
        .count();
    candidates.len().saturating_sub(unmatched)
}

fn unusable_facts(evidence: &StatementEvidence) -> Vec<Finding> {
    let required = [
        unusable(&evidence.account, StatementFact::Account),
        unusable(&evidence.period, StatementFact::Period),
        unusable(&evidence.opening_balance, StatementFact::OpeningBalance),
        unusable(&evidence.closing_balance, StatementFact::ClosingBalance),
        unusable(&evidence.balance_date, StatementFact::BalanceDate),
        unusable(&evidence.currency, StatementFact::Currency)
            .filter(|finding| *finding != Finding::NotFound(StatementFact::Currency)),
    ];
    required.into_iter().flatten().collect()
}

fn unusable<T>(evidence: &Evidence<T>, fact: StatementFact) -> Option<Finding> {
    match evidence {
        Evidence::Found { .. } => None,
        Evidence::NotFound => Some(Finding::NotFound(fact)),
        Evidence::Conflicting { .. } => Some(Finding::Conflicting(fact)),
    }
}

fn compare_entries(rows: &[Row<'_>], entries: &[StatementEntry]) -> Vec<Finding> {
    let signs = if entries.iter().any(|entry| entry.printed_cents < 0) {
        vec![PrintedSign::ChargesPositive, PrintedSign::ChargesNegative]
    } else {
        vec![PrintedSign::NeverPrinted]
    };
    signs
        .into_iter()
        .flat_map(|sign| {
            [SingleDate::Posted, SingleDate::Transacted]
                .map(|single_date| match_entries(rows, entries, sign, single_date))
        })
        .min_by_key(Vec::len)
        .unwrap_or_default()
}

fn match_entries(
    rows: &[Row<'_>],
    entries: &[StatementEntry],
    sign: PrintedSign,
    single_date: SingleDate,
) -> Vec<Finding> {
    let mut most_specific_first: Vec<&StatementEntry> = entries.iter().collect();
    most_specific_first.sort_by_key(|entry| match entry.dates {
        PrintedDates::Two(..) => 0,
        PrintedDates::One(_) => 1,
        PrintedDates::Unclear => 2,
    });
    let mut unmatched_rows = rows.to_vec();
    let mut unmatched_entries = Vec::new();
    for entry in most_specific_first {
        let matching = unmatched_rows.iter().position(|row| {
            amounts_agree(row.transaction, entry, sign)
                && dates_agree(row.transaction, entry.dates, single_date)
        });
        match matching {
            Some(index) => drop(unmatched_rows.remove(index)),
            None => unmatched_entries.push(entry),
        }
    }
    unmatched_entries.sort_by_key(|entry| (entry.page, entry.line));
    unmatched_rows
        .into_iter()
        .map(|row| Finding::RowNotOnStatement { line: row.line })
        .chain(
            unmatched_entries
                .into_iter()
                .map(|entry| Finding::EntryNotInRows {
                    page: entry.page,
                    line: entry.line,
                }),
        )
        .collect()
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

fn rows_outside_period(rows: &[Row<'_>], evidence: &StatementEvidence) -> Vec<Finding> {
    let Some(period) = evidence.period.found() else {
        return Vec::new();
    };
    let is_outside = |transaction: &Transaction| match transaction.posting_date() {
        Some(posted) => !period.contains(posted),
        None => transaction
            .transaction_date()
            .is_some_and(|date| date > period.last()),
    };
    let balance_date_is_outside = evidence
        .balance_date
        .found()
        .is_some_and(|date| !period.contains(*date));
    rows.iter()
        .filter(|row| is_outside(row.transaction))
        .map(|row| Finding::RowOutsidePeriod { line: row.line })
        .chain(balance_date_is_outside.then_some(Finding::BalanceDateOutsidePeriod))
        .collect()
}

fn rows_in_another_currency(rows: &[Row<'_>], evidence: &StatementEvidence) -> Vec<Finding> {
    let currency_of = |row: &Row<'_>| row.transaction.customer_amount().currency();
    let Some(expected) = evidence
        .currency
        .found()
        .copied()
        .or_else(|| rows.first().map(currency_of))
    else {
        return Vec::new();
    };
    rows.iter()
        .filter(|row| currency_of(row) != expected)
        .map(|row| Finding::CurrencyDiffers { line: row.line })
        .collect()
}

fn compare_balances(rows: &[Row<'_>], evidence: &StatementEvidence) -> Option<Finding> {
    let opening = evidence.opening_balance.found().copied()?;
    let closing = evidence.closing_balance.found().copied()?;
    (closing_balance_after(opening, rows) != Some(closing)).then_some(Finding::BalanceChangeDiffers)
}

fn closing_balance_after(opening: AmountOwed, rows: &[Row<'_>]) -> Option<AmountOwed> {
    rows.iter()
        .try_fold(opening.cents(), |owed, row| {
            owed.checked_sub(row.transaction.customer_amount().cents())
        })
        .map(AmountOwed::from_cents)
}
