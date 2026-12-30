use std::collections::BTreeSet;

use statementproof_domain::ExtractionPlan;

use crate::column_matching::suggest_match;
use crate::csv_assessment::assess_csv;
use crate::pdf_assessment::assess_pdf;
use crate::statement_history::repeats_a_bank_id;
use crate::{
    ColumnMatch, ColumnMatchStore, ColumnMatcher, DecisionStore, ExportBlocker, HistoryComparison,
    ItemResult, MissingPostingDates, OwnerDecisions, ParsedStatement, ProposalReader,
    ProposalStore, ReviewCause, StatementGroup, StatementHistory, StoreProblem,
    TransactionProposer, UnknownColumns, VerifiedStatement, compare_with_history,
};

pub trait StatementRecords:
    StatementHistory + DecisionStore + ProposalStore + ColumnMatchStore
{
}

impl<S: StatementHistory + DecisionStore + ProposalStore + ColumnMatchStore> StatementRecords
    for S
{
}

#[derive(Clone, Copy)]
pub struct AssessmentRules<'a> {
    pub missing_posting_dates: MissingPostingDates,
    pub proposals: &'a dyn ProposalReader,
    pub ai: Option<AiReaders<'a>>,
}

#[derive(Clone, Copy)]
pub struct AiReaders<'a> {
    pub pages: &'a dyn TransactionProposer,
    pub columns: &'a dyn ColumnMatcher,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    pub result: ItemResult,
    pub blockers: Vec<ExportBlocker>,
    pub proposed: Option<ParsedStatement>,
    pub suggested_columns: ColumnMatch,
}

pub fn assess_group(
    group: &StatementGroup,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    if let Some(columns) = group.unknown_columns() {
        return assess_columns(columns, rules, records);
    }
    match group.plan {
        ExtractionPlan::Csv { has_pdf_evidence } => {
            assess_csv(group, has_pdf_evidence, decisions, rules, records)
        }
        ExtractionPlan::PdfOnly => assess_pdf(group, decisions, rules, records),
        ExtractionPlan::Review(reason) => Ok(blocked(reason.into())),
    }
}

fn assess_columns(
    columns: &UnknownColumns,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    let suggestion = suggest_match(columns, records)?;
    let waits_for_ai = rules.ai.is_some() && suggestion.needs_ai;
    let unfinished = waits_for_ai.then_some(ReviewCause::AiReadingUnfinished);
    Ok(Assessment {
        result: needs_review([ReviewCause::ColumnsUnknown].into_iter().chain(unfinished)),
        blockers: Vec::new(),
        proposed: None,
        suggested_columns: suggestion.columns,
    })
}

pub(crate) fn blocked_by(
    blockers: Vec<ExportBlocker>,
    cause_of: fn(ExportBlocker) -> ReviewCause,
) -> Assessment {
    Assessment {
        blockers: blockers.clone(),
        ..decided(needs_review(blockers.into_iter().map(cause_of)))
    }
}

pub(crate) fn record(
    statement: VerifiedStatement,
    history: &impl StatementHistory,
) -> Result<Assessment, StoreProblem> {
    let key = &statement.contents().key;
    let recorded = history.statements_sharing_days(&key.account, key.period)?;
    Ok(match compare_with_history(&statement, &recorded) {
        HistoryComparison::Unchanged => decided(ItemResult::Unchanged(key.clone())),
        HistoryComparison::Conflict(conflict) => blocked(conflict.into()),
        HistoryComparison::New | HistoryComparison::Corrected(_)
            if repeats_a_bank_id(statement.contents(), history)? =>
        {
            blocked(ReviewCause::BankIdsRepeat)
        }
        HistoryComparison::New => decided(ItemResult::New(statement)),
        HistoryComparison::Corrected(correction) => decided(ItemResult::Corrected(correction)),
    })
}

pub(crate) fn blocked(cause: ReviewCause) -> Assessment {
    decided(needs_review([cause]))
}

pub(crate) fn decided(result: ItemResult) -> Assessment {
    Assessment {
        result,
        blockers: Vec::new(),
        proposed: None,
        suggested_columns: ColumnMatch::new(),
    }
}

pub(crate) fn needs_review(causes: impl IntoIterator<Item = ReviewCause>) -> ItemResult {
    ItemResult::NeedsReview(causes.into_iter().collect::<BTreeSet<_>>())
}
