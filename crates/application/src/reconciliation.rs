use std::collections::BTreeSet;

use statementproof_domain::AmountOwed;

use crate::entry_matching::{Matching, Row, is_a_sign_printed, match_entries, readable_rows};
use crate::{
    Evidence, Finding, PrintedDates, ProposedRow, StatementEntry, StatementEvidence, StatementFact,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciliation {
    pub findings: Vec<Finding>,
    pub unproven_posting_dates: BTreeSet<usize>,
}

#[must_use]
pub fn reconcile(proposed: &[ProposedRow], evidence: &StatementEvidence) -> Reconciliation {
    let unusable = unusable_facts(evidence);
    if evidence.period.found().is_none() {
        return Reconciliation {
            findings: unusable,
            unproven_posting_dates: BTreeSet::new(),
        };
    }
    let rows = readable_rows(proposed);
    let matching = match_entries(&rows, &evidence.entries);
    let findings = unusable
        .into_iter()
        .chain(unread_rows(proposed))
        .chain(rows_not_on_the_pdf(&matching.unmatched_rows))
        .chain(entries_not_read(&matching.unmatched_entries))
        .chain(balance_date_outside_period(evidence))
        .chain(compare_balances(&rows, evidence));
    Reconciliation {
        findings: findings.collect(),
        unproven_posting_dates: posting_dates_only_ai_claims(&matching),
    }
}

pub(crate) fn rows_of_unproven_direction(
    proposed: &[ProposedRow],
    entries: &[StatementEntry],
) -> Vec<Finding> {
    if is_a_sign_printed(entries) {
        return Vec::new();
    }
    rows_that_cancel_out(&readable_rows(proposed))
        .map(|row| Finding::DirectionUnproven { row: row.number })
        .collect()
}

fn rows_that_cancel_out<'a>(rows: &'a [Row<'a>]) -> impl Iterator<Item = &'a Row<'a>> {
    let cents: Vec<i64> = rows
        .iter()
        .map(|row| row.transaction.amount.cents())
        .collect();
    positions_that_cancel_out(&cents)
        .into_iter()
        .filter_map(|position| rows.get(position))
}

fn positions_that_cancel_out(cents: &[i64]) -> Vec<usize> {
    let is_nothing_in_total = cents.iter().copied().map(i128::from).sum::<i128>() == 0;
    let has_an_opposite = |amount: i64| {
        cents
            .iter()
            .any(|other| other.checked_neg() == Some(amount))
    };
    cents
        .iter()
        .enumerate()
        .filter(|(_, amount)| **amount != 0)
        .filter(|(_, amount)| is_nothing_in_total || has_an_opposite(**amount))
        .map(|(position, _)| position)
        .collect()
}

fn rows_not_on_the_pdf(unmatched: &[Row<'_>]) -> Vec<Finding> {
    rows_that_cancel_out(unmatched)
        .map(|row| Finding::RowNotOnPdf { row: row.number })
        .collect()
}

fn entries_not_read(entries: &[&StatementEntry]) -> impl Iterator<Item = Finding> {
    entries.iter().map(|entry| Finding::EntryNotRead {
        page: entry.page,
        line: entry.line,
    })
}

fn posting_dates_only_ai_claims(matching: &Matching<'_>) -> BTreeSet<usize> {
    let is_the_only_date = |row: &Row<'_>| row.transaction.transaction_date().is_none();
    let on_an_entry = matching
        .pairs
        .iter()
        .filter(|(row, entry)| {
            !row.posting_date_is_printed_by(entry)
                && (is_the_only_date(row) || matches!(entry.dates, PrintedDates::One(_)))
        })
        .map(|(row, _)| row.number);
    let elsewhere = matching
        .unmatched_rows
        .iter()
        .filter(|row| is_the_only_date(row))
        .map(|row| row.number);
    on_an_entry.chain(elsewhere).collect()
}

fn unread_rows(proposed: &[ProposedRow]) -> impl Iterator<Item = Finding> {
    proposed
        .iter()
        .filter(|row| row.outcome.is_err())
        .map(|row| Finding::RowUnread { row: row.number })
}

pub(crate) fn unusable_facts(evidence: &StatementEvidence) -> Vec<Finding> {
    [
        unusable(&evidence.account, StatementFact::Account),
        unusable(&evidence.period, StatementFact::Period),
        unusable(&evidence.opening_balance, StatementFact::OpeningBalance),
        unusable(&evidence.closing_balance, StatementFact::ClosingBalance),
        unusable(&evidence.balance_date, StatementFact::BalanceDate),
        unusable(&evidence.currency, StatementFact::Currency),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn unusable<T>(evidence: &Evidence<T>, fact: StatementFact) -> Option<Finding> {
    match evidence {
        Evidence::Found { .. } | Evidence::Confirmed { .. } => None,
        Evidence::NotFound => Some(Finding::NotFound(fact)),
        Evidence::Conflicting { .. } => Some(Finding::Conflicting(fact)),
    }
}

fn balance_date_outside_period(evidence: &StatementEvidence) -> Option<Finding> {
    let period = evidence.period.found()?;
    let balance_date = evidence.balance_date.found()?;
    (!period.contains(*balance_date)).then_some(Finding::BalanceDateOutsidePeriod)
}

fn compare_balances(rows: &[Row<'_>], evidence: &StatementEvidence) -> Option<Finding> {
    let opening = evidence.opening_balance.found().copied()?;
    let closing = evidence.closing_balance.found().copied()?;
    (closing_balance_after(opening, rows) != Some(closing)).then_some(Finding::BalanceChangeDiffers)
}

fn closing_balance_after(opening: AmountOwed, rows: &[Row<'_>]) -> Option<AmountOwed> {
    rows.iter()
        .try_fold(opening, |owed, row| owed.after(row.transaction.amount))
}
