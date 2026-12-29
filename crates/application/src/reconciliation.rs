use std::collections::BTreeSet;

use statementproof_domain::AmountOwed;

use crate::entry_matching::{Matching, Row, match_entries, readable_rows};
use crate::statement_coverage::Coverage;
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
    CurrencyDiffers { line: u64 },
    BalanceDateOutsidePeriod,
    BalanceChangeDiffers,
    NoRowInPeriod,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciliation {
    pub findings: Vec<Finding>,
    pub rows_not_covered: Vec<u64>,
    pub unproven_posting_dates: BTreeSet<u64>,
}

struct Comparison<'a> {
    covered: Vec<Row<'a>>,
    not_covered: BTreeSet<u64>,
    unproven_posting_dates: BTreeSet<u64>,
    findings: Vec<Finding>,
}

#[must_use]
pub fn reconcile(statement: &ParsedStatement, evidence: &StatementEvidence) -> Reconciliation {
    conclude(statement, evidence, compare_entries(statement, evidence))
}

#[must_use]
pub fn reconcile_without_pdf(
    statement: &ParsedStatement,
    confirmed: &StatementEvidence,
) -> Reconciliation {
    conclude(statement, confirmed, select_by_period(statement, confirmed))
}

#[must_use]
pub fn reconcile_proposals(
    proposed: &ParsedStatement,
    evidence: &StatementEvidence,
) -> Reconciliation {
    let covered = readable_rows(proposed);
    let matching = match_entries(&covered, &evidence.entries);
    let invented = rows_that_cancel_out(&matching.unmatched_rows);
    let comparison = Comparison {
        not_covered: BTreeSet::new(),
        unproven_posting_dates: posting_dates_only_ai_claims(&matching),
        findings: rows_not_on_statement(&invented)
            .chain(entries_not_in_rows(&matching.unmatched_entries))
            .collect(),
        covered,
    };
    conclude(proposed, evidence, comparison)
}

fn rows_that_cancel_out<'a>(rows: &[Row<'a>]) -> Vec<Row<'a>> {
    let cents = |row: &Row<'_>| i128::from(row.transaction.customer_amount().cents());
    let is_nothing_in_total = rows.iter().map(cents).sum::<i128>() == 0;
    let cancels = |one: &Row<'_>, other: &Row<'_>| cents(one).checked_neg() == Some(cents(other));
    rows.iter()
        .filter(|row| cents(row) != 0)
        .filter(|row| is_nothing_in_total || rows.iter().any(|other| cancels(other, row)))
        .copied()
        .collect()
}

fn posting_dates_only_ai_claims(matching: &Matching<'_>) -> BTreeSet<u64> {
    let is_the_only_date = |row: &Row<'_>| row.transaction.transaction_date().is_none();
    let on_an_entry = matching
        .pairs
        .iter()
        .filter(|(row, entry)| {
            !row.posting_date_is_printed_by(entry)
                && (is_the_only_date(row) || matches!(entry.dates, PrintedDates::One(_)))
        })
        .map(|(row, _)| row.line);
    let elsewhere = matching
        .unmatched_rows
        .iter()
        .filter(|row| is_the_only_date(row))
        .map(|row| row.line);
    on_an_entry.chain(elsewhere).collect()
}

fn transaction_dates_named_posting_dates(matching: &Matching<'_>) -> BTreeSet<u64> {
    matching
        .pairs
        .iter()
        .filter(|(row, entry)| {
            row.transaction.posting_date().is_some()
                && matches!(entry.dates, PrintedDates::Two(..))
                && !row.posting_date_is_printed_by(entry)
        })
        .map(|(row, _)| row.line)
        .collect()
}

fn compare_entries<'a>(
    statement: &'a ParsedStatement,
    evidence: &'a StatementEvidence,
) -> Comparison<'a> {
    let coverage = Coverage::of(&readable_rows(statement), evidence);
    let matching = match_entries(&coverage.may_be_inside(), &evidence.entries);
    let near_the_edge = lines(&coverage.near_the_edge);
    let (posted_elsewhere, missing): (Vec<Row<'_>>, Vec<Row<'_>>) = matching
        .unmatched_rows
        .iter()
        .partition(|row| near_the_edge.contains(&row.line));
    let mut not_covered = lines(&coverage.outside);
    not_covered.extend(lines(&posted_elsewhere));
    let covered: Vec<Row<'_>> = coverage
        .may_be_inside()
        .into_iter()
        .filter(|row| !not_covered.contains(&row.line))
        .collect();
    Comparison {
        covered,
        not_covered,
        unproven_posting_dates: transaction_dates_named_posting_dates(&matching),
        findings: rows_not_on_statement(&missing)
            .chain(entries_not_in_rows(&matching.unmatched_entries))
            .collect(),
    }
}

fn rows_not_on_statement(rows: &[Row<'_>]) -> impl Iterator<Item = Finding> {
    rows.iter()
        .map(|row| Finding::RowNotOnStatement { line: row.line })
}

fn entries_not_in_rows(entries: &[&StatementEntry]) -> impl Iterator<Item = Finding> {
    entries.iter().map(|entry| Finding::EntryNotInRows {
        page: entry.page,
        line: entry.line,
    })
}

fn select_by_period<'a>(
    statement: &'a ParsedStatement,
    confirmed: &StatementEvidence,
) -> Comparison<'a> {
    let coverage = Coverage::of(&readable_rows(statement), confirmed);
    let (near_the_end, too_early): (Vec<Row<'_>>, Vec<Row<'_>>) =
        coverage.near_the_edge.into_iter().partition(|row| {
            let period = confirmed.period.found();
            row.transaction
                .transaction_date()
                .is_some_and(|date| period.is_some_and(|period| period.contains(date)))
        });
    let mut not_covered = lines(&coverage.outside);
    not_covered.extend(lines(&too_early));
    let covered = [coverage.inside, near_the_end].concat();
    let is_another_period = covered.is_empty() && !not_covered.is_empty();
    Comparison {
        covered,
        not_covered,
        unproven_posting_dates: BTreeSet::new(),
        findings: is_another_period
            .then_some(Finding::NoRowInPeriod)
            .into_iter()
            .collect(),
    }
}

fn lines(rows: &[Row<'_>]) -> BTreeSet<u64> {
    rows.iter().map(|row| row.line).collect()
}

fn conclude(
    statement: &ParsedStatement,
    evidence: &StatementEvidence,
    comparison: Comparison<'_>,
) -> Reconciliation {
    let Comparison {
        covered,
        not_covered,
        unproven_posting_dates,
        findings: differences,
    } = comparison;
    let mut findings = unusable_facts(evidence);
    findings.extend(unread_rows(statement));
    findings.extend(differences);
    findings.extend(balance_date_outside_period(evidence));
    findings.extend(rows_in_another_currency(&covered, evidence));
    findings.extend(compare_balances(&covered, evidence));
    Reconciliation {
        findings,
        rows_not_covered: not_covered.into_iter().collect(),
        unproven_posting_dates,
    }
}

pub(crate) fn unread_rows(statement: &ParsedStatement) -> impl Iterator<Item = Finding> {
    statement
        .rows
        .iter()
        .filter(|row| row.outcome.is_err())
        .map(|row| Finding::UnreadRow { line: row.line })
}

pub(crate) fn unusable_facts(evidence: &StatementEvidence) -> Vec<Finding> {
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
    rows.iter().try_fold(opening, |owed, row| {
        owed.after(row.transaction.customer_amount())
    })
}
