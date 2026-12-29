use std::mem;

use statementproof_domain::StatementPeriod;

use crate::entry_matching::{Row, count_shared_entries, readable_rows};
use crate::statement_coverage::Coverage;
use crate::{ParsedStatement, PrintedDates, StatementEntry, StatementEvidence};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchCertainty {
    Alone,
    MostEntriesShared,
    Unclear,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementMatch {
    pub csvs: Vec<usize>,
    pub pdfs: Vec<usize>,
    pub certainty: MatchCertainty,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Likeness {
    MostEntriesShared,
    Possible,
    Unrelated,
}

#[must_use]
pub fn match_statements(
    csvs: &[&ParsedStatement],
    pdfs: &[&StatementEvidence],
) -> Vec<StatementMatch> {
    let pairs: Vec<(usize, usize, Likeness)> = csvs
        .iter()
        .enumerate()
        .flat_map(|(csv, statement)| {
            let rows = readable_rows(statement);
            pdfs.iter()
                .enumerate()
                .map(move |(pdf, evidence)| (csv, pdf, compare(&rows, evidence)))
        })
        .collect();
    let mut groups: Vec<StatementMatch> = (0..csvs.len())
        .map(|csv| alone(vec![csv], Vec::new()))
        .chain((0..pdfs.len()).map(|pdf| alone(Vec::new(), vec![pdf])))
        .collect();

    for (csv, pdf, likeness) in &pairs {
        if *likeness == Likeness::MostEntriesShared {
            join(&mut groups, *csv, *pdf, MatchCertainty::MostEntriesShared);
        }
    }
    for (csv, pdf, likeness) in &pairs {
        let is_settled = groups.iter().any(|group| {
            group.certainty == MatchCertainty::MostEntriesShared && holds(group, *csv, *pdf)
        });
        if *likeness == Likeness::Possible && !is_settled {
            join(&mut groups, *csv, *pdf, MatchCertainty::Unclear);
        }
    }
    groups
        .into_iter()
        .flat_map(|group| split_by_period(group, pdfs))
        .collect()
}

fn split_by_period(group: StatementMatch, pdfs: &[&StatementEvidence]) -> Vec<StatementMatch> {
    let periods: Option<Vec<StatementPeriod>> = group
        .pdfs
        .iter()
        .map(|pdf| pdfs.get(*pdf)?.period.found().copied())
        .collect();
    let is_one_csv_over_consecutive_pdfs = group.certainty == MatchCertainty::MostEntriesShared
        && group.csvs.len() == 1
        && periods.is_some_and(never_overlap);
    if !is_one_csv_over_consecutive_pdfs {
        return vec![group];
    }
    group
        .pdfs
        .iter()
        .map(|pdf| StatementMatch {
            csvs: group.csvs.clone(),
            pdfs: vec![*pdf],
            certainty: group.certainty,
        })
        .collect()
}

fn never_overlap(mut periods: Vec<StatementPeriod>) -> bool {
    periods.sort_by_key(|period| period.first());
    periods
        .iter()
        .zip(periods.iter().skip(1))
        .all(|(earlier, later)| !earlier.overlaps(*later))
}

fn alone(csvs: Vec<usize>, pdfs: Vec<usize>) -> StatementMatch {
    StatementMatch {
        csvs,
        pdfs,
        certainty: MatchCertainty::Alone,
    }
}

fn holds(group: &StatementMatch, csv: usize, pdf: usize) -> bool {
    group.csvs.contains(&csv) || group.pdfs.contains(&pdf)
}

fn join(groups: &mut Vec<StatementMatch>, csv: usize, pdf: usize, certainty: MatchCertainty) {
    let (joined, mut others): (Vec<StatementMatch>, Vec<StatementMatch>) = mem::take(groups)
        .into_iter()
        .partition(|group| holds(group, csv, pdf));
    let mut csvs: Vec<usize> = joined.iter().flat_map(|group| group.csvs.clone()).collect();
    let mut pdfs: Vec<usize> = joined.into_iter().flat_map(|group| group.pdfs).collect();
    csvs.sort_unstable();
    pdfs.sort_unstable();
    others.push(StatementMatch {
        csvs,
        pdfs,
        certainty,
    });
    *groups = others;
}

fn compare(rows: &[Row<'_>], evidence: &StatementEvidence) -> Likeness {
    let entries = &evidence.entries;
    if entries.is_empty() {
        return if may_cover_the_same_dates(rows, evidence) {
            Likeness::Possible
        } else {
            Likeness::Unrelated
        };
    }
    let dated: Vec<StatementEntry> = entries
        .iter()
        .filter(|entry| entry.dates != PrintedDates::Unclear)
        .cloned()
        .collect();
    let coverage = Coverage::of(rows, evidence);
    let comparable = coverage.may_be_inside();
    let shared = count_shared_entries(&comparable, &dated);
    if is_most(shared, coverage.inside.len()) && is_most(shared, entries.len()) {
        Likeness::MostEntriesShared
    } else if count_shared_entries(&comparable, entries) > 0 {
        Likeness::Possible
    } else {
        Likeness::Unrelated
    }
}

pub(crate) fn is_most(shared: usize, total: usize) -> bool {
    shared > total / 2
}

fn may_cover_the_same_dates(rows: &[Row<'_>], evidence: &StatementEvidence) -> bool {
    evidence.period.found().is_none_or(|period| {
        rows.is_empty()
            || rows.iter().any(|row| {
                [
                    row.transaction.transaction_date(),
                    row.transaction.posting_date(),
                ]
                .into_iter()
                .flatten()
                .any(|date| period.contains(date))
            })
    })
}
