use std::collections::{BTreeMap, BTreeSet};

use statementproof_domain::{Date, ExtractionPlan, Fingerprint};

use crate::entry_matching::readable_rows;
use crate::{
    ConfirmedStatement, OwnerDecisions, ParsedStatement, RefusedFile, SourceFile, StatementFile,
    StatementGroup, StatementIntake, reconcile, reconcile_without_pdf,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub rows: Vec<RowsLeftOut>,
    pub refused: Vec<RefusedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowsLeftOut {
    pub file: StatementFile,
    pub count: usize,
    pub days: Option<(Date, Date)>,
}

#[must_use]
pub fn left_out(intake: &StatementIntake, decisions: &OwnerDecisions) -> LeftOut {
    let mut csvs: BTreeMap<Fingerprint, (&SourceFile, BTreeSet<u64>)> = BTreeMap::new();
    for group in &intake.groups {
        let confirmed = decisions.statement_facts(&group.source_set());
        for source in &group.sources {
            let Some(statement) = source.content.statement() else {
                continue;
            };
            let rows = rows_not_covered(group, statement, &confirmed);
            csvs.entry(source.fingerprint)
                .and_modify(|(_, left)| left.retain(|line| rows.contains(line)))
                .or_insert((source, rows));
        }
    }
    LeftOut {
        rows: csvs
            .into_values()
            .filter_map(|(source, lines)| describe(source, &lines))
            .collect(),
        refused: intake.refused.clone(),
    }
}

fn rows_not_covered(
    group: &StatementGroup,
    statement: &ParsedStatement,
    confirmed: &ConfirmedStatement,
) -> BTreeSet<u64> {
    let reconciliation = match (group.plan, group.pdf()) {
        (ExtractionPlan::Csv { .. }, Some((_, evidence))) => {
            reconcile(statement, &confirmed.fill_gaps(evidence))
        }
        (ExtractionPlan::Csv { .. }, None) => {
            reconcile_without_pdf(statement, &confirmed.as_evidence())
        }
        _ => return BTreeSet::new(),
    };
    reconciliation.rows_not_covered.into_iter().collect()
}

fn describe(source: &SourceFile, lines: &BTreeSet<u64>) -> Option<RowsLeftOut> {
    let statement = source.content.statement()?;
    let dates: BTreeSet<Date> = readable_rows(statement)
        .iter()
        .filter(|row| lines.contains(&row.line))
        .filter_map(|row| {
            let transaction = row.transaction;
            transaction
                .posting_date()
                .or(transaction.transaction_date())
        })
        .collect();
    (!lines.is_empty()).then(|| RowsLeftOut {
        file: source.file.clone(),
        count: lines.len(),
        days: dates.first().copied().zip(dates.last().copied()),
    })
}
