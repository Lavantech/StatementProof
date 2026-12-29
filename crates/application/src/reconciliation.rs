use std::collections::BTreeSet;

use syncengine_domain::AmountOwed;

use crate::entry_matching::{Row, match_entries, readable_rows};
use crate::statement_coverage::Coverage;
use crate::{Evidence, ParsedStatement, StatementEvidence};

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
    CurrencyDiffers { line: u64 },
    BalanceDateOutsidePeriod,
    BalanceChangeDiffers,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciliation {
    pub findings: Vec<Finding>,
    pub rows_not_covered: Vec<u64>,
}

#[must_use]
pub fn reconcile(statement: &ParsedStatement, evidence: &StatementEvidence) -> Reconciliation {
    let coverage = Coverage::of(&readable_rows(statement), evidence);
    let unmatched = match_entries(&coverage.may_be_inside(), &evidence.entries);
    let lines = |rows: &[Row<'_>]| -> BTreeSet<u64> { rows.iter().map(|row| row.line).collect() };
    let near_the_edge = lines(&coverage.near_the_edge);
    let (posted_elsewhere, missing): (Vec<Row<'_>>, Vec<Row<'_>>) = unmatched
        .rows
        .into_iter()
        .partition(|row| near_the_edge.contains(&row.line));
    let mut not_covered = lines(&coverage.outside);
    not_covered.extend(lines(&posted_elsewhere));
    let covered: Vec<Row<'_>> = coverage
        .may_be_inside()
        .into_iter()
        .filter(|row| !not_covered.contains(&row.line))
        .collect();

    let mut findings = unusable_facts(evidence);
    findings.extend(unread_rows(statement));
    findings.extend(
        missing
            .iter()
            .map(|row| Finding::RowNotOnStatement { line: row.line }),
    );
    findings.extend(
        unmatched
            .entries
            .iter()
            .map(|entry| Finding::EntryNotInRows {
                page: entry.page,
                line: entry.line,
            }),
    );
    findings.extend(balance_date_outside_period(evidence));
    findings.extend(rows_in_another_currency(&covered, evidence));
    findings.extend(compare_balances(&covered, evidence));
    Reconciliation {
        findings,
        rows_not_covered: not_covered.into_iter().collect(),
    }
}

fn unread_rows(statement: &ParsedStatement) -> impl Iterator<Item = Finding> {
    statement
        .rows
        .iter()
        .filter(|row| row.outcome.is_err())
        .map(|row| Finding::UnreadRow { line: row.line })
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

fn balance_date_outside_period(evidence: &StatementEvidence) -> Option<Finding> {
    let period = evidence.period.found()?;
    let balance_date = evidence.balance_date.found()?;
    (!period.contains(*balance_date)).then_some(Finding::BalanceDateOutsidePeriod)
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
