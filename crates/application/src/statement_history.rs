use std::collections::{BTreeMap, BTreeSet};

use statementproof_domain::{AmountOwed, Currency, Fingerprint, MaskedAccount, StatementPeriod};

use crate::transaction_pairing::merge_into_recorded;
use crate::{
    ExportFormat, FileState, ItemResult, PublishedFile, RecordedExport, StatementContents,
    StatementKey, VerifiedStatement,
};

pub trait StatementHistory {
    fn statements(&self) -> Result<Vec<RecordedStatement>, StoreProblem>;

    fn details(
        &self,
        statement: &StatementRevision,
    ) -> Result<Option<VerifiedStatement>, StoreProblem>;

    fn balances_sharing_days(
        &self,
        account: &MaskedAccount,
        period: StatementPeriod,
    ) -> Result<Vec<RecordedBalances>, StoreProblem>;

    fn recorded_currencies(
        &self,
        account: &MaskedAccount,
    ) -> Result<BTreeSet<Currency>, StoreProblem>;

    fn recorded_pdfs(&self) -> Result<BTreeMap<Fingerprint, StatementKey>, StoreProblem>;

    fn bank_ids_outside(&self, statement: &StatementKey) -> Result<BTreeSet<String>, StoreProblem>;

    fn record_result(&mut self, pdf: &Fingerprint, result: &ItemResult)
    -> Result<(), StoreProblem>;

    fn record_export(
        &mut self,
        exported: &StatementRevision,
        format: ExportFormat,
        positions: &BTreeSet<usize>,
        file: &PublishedFile,
    ) -> Result<(), StoreProblem>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreProblem {
    Unavailable,
    Damaged,
    ChangedMeanwhile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementRevision {
    pub key: StatementKey,
    pub revision: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedBalances {
    pub revision: StatementRevision,
    pub opening_balance: AmountOwed,
    pub closing_balance: AmountOwed,
    pub is_forgotten: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedStatement {
    pub revision: StatementRevision,
    pub opening_balance: AmountOwed,
    pub closing_balance: AmountOwed,
    pub transactions: Option<usize>,
    pub exports: Vec<RecordedExport>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryComparison {
    New,
    Unchanged,
    Corrected(Correction),
    Conflict(HistoryConflict),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    pub corrects: StatementRevision,
    pub statement: VerifiedStatement,
    pub changed: BTreeSet<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryConflict {
    OverlapsAnotherStatement,
    DiffersFromRecorded,
    DetailsForgotten,
}

impl RecordedStatement {
    #[must_use]
    pub fn never_exported(&self) -> BTreeSet<usize> {
        self.positions_outside(|_| true)
    }

    #[must_use]
    pub fn not_exported(&self) -> BTreeSet<usize> {
        self.positions_outside(|export| export.state != FileState::Gone)
    }

    pub(crate) fn not_exported_as(&self, format: ExportFormat) -> BTreeSet<usize> {
        self.positions_outside(|export| export.format == format && export.state != FileState::Gone)
    }

    pub(crate) fn is_missing_a_file(&self, format: ExportFormat) -> bool {
        let not_exported = self.not_exported_as(format);
        self.exports
            .iter()
            .any(|export| export.format == format && !export.positions.is_disjoint(&not_exported))
    }

    fn positions_outside(&self, counts: impl Fn(&RecordedExport) -> bool) -> BTreeSet<usize> {
        let mut positions = self.positions();
        for export in self.exports.iter().filter(|export| counts(export)) {
            positions.retain(|position| !export.positions.contains(position));
        }
        positions
    }

    pub(crate) fn positions(&self) -> BTreeSet<usize> {
        match self.transactions {
            Some(transactions) => (0..transactions).collect(),
            None => {
                let exported = self.exports.iter().flat_map(|export| &export.positions);
                exported.copied().collect()
            }
        }
    }
}

pub fn compare_with_history(
    incoming: &VerifiedStatement,
    history: &impl StatementHistory,
) -> Result<HistoryComparison, StoreProblem> {
    let contents = incoming.contents();
    let key = &contents.key;
    let mut recorded = history.balances_sharing_days(&key.account, key.period)?;
    recorded.retain(|statement| statement.revision.key.currency == key.currency);
    let mut same_statement = None;
    for statement in &recorded {
        if statement.revision.key == *key {
            same_statement = Some(&statement.revision);
        } else if shares_unexplained_days(statement, contents) {
            return Ok(HistoryComparison::Conflict(
                HistoryConflict::OverlapsAnotherStatement,
            ));
        }
    }
    let Some(same_statement) = same_statement else {
        return Ok(HistoryComparison::New);
    };
    Ok(match history.details(same_statement)? {
        Some(known) => compare_same_statement(same_statement, known.contents(), contents),
        None => HistoryComparison::Conflict(HistoryConflict::DetailsForgotten),
    })
}

pub(crate) fn repeats_a_bank_id(
    incoming: &StatementContents,
    history: &impl StatementHistory,
) -> Result<bool, StoreProblem> {
    let transactions = incoming.transactions.iter();
    let mut ids = transactions
        .filter_map(|transaction| transaction.bank_id.as_ref())
        .peekable();
    if ids.peek().is_none() {
        return Ok(false);
    }
    let mut seen = history.bank_ids_outside(&incoming.key)?;
    Ok(ids.any(|id| !seen.insert(id.clone())))
}

fn shares_unexplained_days(recorded: &RecordedBalances, incoming: &StatementContents) -> bool {
    let earlier_period = recorded.revision.key.period;
    let period = incoming.key.period;
    let is_followed_by = |last, closing, first, opening| last == first && closing == opening;
    let meet_on_one_day = is_followed_by(
        earlier_period.last(),
        recorded.closing_balance,
        period.first(),
        incoming.opening_balance,
    ) || is_followed_by(
        period.last(),
        incoming.closing_balance,
        earlier_period.first(),
        recorded.opening_balance,
    );
    earlier_period.overlaps(period) && !meet_on_one_day
}

fn compare_same_statement(
    recorded: &StatementRevision,
    known: &StatementContents,
    incoming: &StatementContents,
) -> HistoryComparison {
    let Some(transactions) = merge_into_recorded(&known.transactions, &incoming.transactions)
    else {
        return HistoryComparison::Conflict(HistoryConflict::DiffersFromRecorded);
    };
    let changed: BTreeSet<usize> = known
        .transactions
        .iter()
        .zip(&transactions)
        .enumerate()
        .filter(|(_, (before, after))| before != after)
        .map(|(position, _)| position)
        .collect();
    let corrected = StatementContents {
        transactions,
        ..incoming.clone()
    };
    if corrected == *known {
        return HistoryComparison::Unchanged;
    }
    VerifiedStatement::from_record(corrected).map_or(
        HistoryComparison::Conflict(HistoryConflict::DiffersFromRecorded),
        |statement| {
            HistoryComparison::Corrected(Correction {
                corrects: recorded.clone(),
                statement,
                changed,
            })
        },
    )
}
