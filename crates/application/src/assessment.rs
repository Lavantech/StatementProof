use std::collections::BTreeSet;

use syncengine_domain::{ExtractionPlan, Fingerprint};

use crate::ai_reading::proposals_of_every_page;
use crate::column_matching::earlier_match;
use crate::reconciliation::unusable_facts;
use crate::{
    ColumnMatch, ColumnMatchStore, ColumnMatcher, ConfirmedStatement, DecisionStore, Evidence,
    ExportBlocker, HistoryComparison, ItemResult, MissingPostingDates, ParsedStatement,
    ProposalReader, ProposalStore, ReviewCause, SourceContent, StatementEvidence, StatementGroup,
    StatementHistory, StatementProblem, StoreProblem, TransactionProposer, UnknownColumns,
    VerifiedStatement, compare_with_history,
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
    confirmed: &ConfirmedStatement,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    if let Some(columns) = group.unknown_columns() {
        return assess_columns(columns, rules, records);
    }
    match group.plan {
        ExtractionPlan::Csv { has_pdf_evidence } => {
            let is_confirmed = *confirmed != ConfirmedStatement::default();
            if !has_pdf_evidence && !is_confirmed {
                return Ok(blocked(ReviewCause::PdfMissing));
            }
            match verify(group, confirmed, rules.missing_posting_dates) {
                Some(verified) => conclude(verified, ReviewCause::from, records),
                None => Ok(blocked(ReviewCause::SourceUnreadable)),
            }
        }
        ExtractionPlan::PdfOnly => match group.pdf() {
            Some((pdf, evidence)) => {
                assess_pdf(pdf, &confirmed.fill_gaps(evidence), rules, records)
            }
            None => Ok(blocked(ReviewCause::SourceUnreadable)),
        },
        ExtractionPlan::Review(reason) => Ok(blocked(reason.into())),
    }
}

fn assess_columns(
    columns: &UnknownColumns,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    let earlier = earlier_match(columns, records)?;
    let waits_for_ai = rules.ai.is_some() && earlier.is_none();
    let unfinished = waits_for_ai.then_some(ReviewCause::AiReadingUnfinished);
    Ok(Assessment {
        result: needs_review([ReviewCause::ColumnsUnknown].into_iter().chain(unfinished)),
        blockers: Vec::new(),
        proposed: None,
        suggested_columns: columns.suggest(earlier),
    })
}

fn verify(
    group: &StatementGroup,
    confirmed: &ConfirmedStatement,
    missing_posting_dates: MissingPostingDates,
) -> Option<Result<VerifiedStatement, Vec<ExportBlocker>>> {
    let statement = group
        .sources
        .iter()
        .find_map(|source| source.content.statement())?;
    let is_paired = matches!(
        group.plan,
        ExtractionPlan::Csv {
            has_pdf_evidence: true
        }
    );
    match group.pdf() {
        Some((_, evidence)) => Some(VerifiedStatement::verify(
            statement,
            &confirmed.fill_gaps(evidence),
            missing_posting_dates,
        )),
        None if is_paired => None,
        None => Some(VerifiedStatement::verify_without_pdf(
            statement,
            confirmed,
            missing_posting_dates,
        )),
    }
}

fn assess_pdf(
    pdf: &Fingerprint,
    evidence: &StatementEvidence,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    if are_details_forgotten(evidence, records)? {
        return Ok(blocked(ReviewCause::DetailsForgotten));
    }
    let Some(proposals) = proposals_of_every_page(pdf, &evidence.text.pages, records)? else {
        return Ok(blocked(match rules.ai {
            Some(_) => ReviewCause::AiReadingUnfinished,
            None => ReviewCause::AiNeeded,
        }));
    };
    let Some(currency) = evidence.currency.found() else {
        return conclude(Err(unusable_values(evidence)), about_proposals, records);
    };
    let proposed = rules
        .proposals
        .read_proposals(evidence, *currency, &proposals);
    let verified =
        VerifiedStatement::verify_proposals(&proposed, evidence, rules.missing_posting_dates);
    Ok(Assessment {
        proposed: Some(proposed),
        ..conclude(verified, about_proposals, records)?
    })
}

fn are_details_forgotten(
    evidence: &StatementEvidence,
    history: &impl StatementHistory,
) -> Result<bool, StoreProblem> {
    let is_same = |account, period| {
        evidence.account.found() == Some(account) && evidence.period.found() == Some(period)
    };
    Ok(history.statements()?.iter().any(|recorded| {
        let key = &recorded.revision.key;
        recorded.details.is_none() && is_same(&key.account, &key.period)
    }))
}

fn unusable_values(evidence: &StatementEvidence) -> Vec<ExportBlocker> {
    let is_currency_missing = matches!(evidence.currency, Evidence::NotFound);
    unusable_facts(evidence)
        .into_iter()
        .map(ExportBlocker::Disagreement)
        .chain(is_currency_missing.then_some(ExportBlocker::CurrencyNotStated))
        .collect()
}

fn about_proposals(blocker: ExportBlocker) -> ReviewCause {
    match blocker.into() {
        ReviewCause::CsvRowUnread => ReviewCause::AiRowUnread,
        ReviewCause::PdfEntryNotInCsv => ReviewCause::PdfEntryNotReadByAi,
        cause => cause,
    }
}

fn conclude(
    verified: Result<VerifiedStatement, Vec<ExportBlocker>>,
    cause_of: fn(ExportBlocker) -> ReviewCause,
    history: &impl StatementHistory,
) -> Result<Assessment, StoreProblem> {
    match verified {
        Ok(statement) => record(statement, history),
        Err(blockers) => Ok(Assessment {
            result: needs_review(blockers.iter().copied().map(cause_of)),
            blockers,
            proposed: None,
            suggested_columns: ColumnMatch::new(),
        }),
    }
}

fn record(
    statement: VerifiedStatement,
    history: &impl StatementHistory,
) -> Result<Assessment, StoreProblem> {
    let key = &statement.contents().key;
    let recorded = history.statements_of(&key.account, key.currency)?;
    let result = match compare_with_history(&statement, &recorded) {
        HistoryComparison::New => ItemResult::New(statement),
        HistoryComparison::Unchanged => ItemResult::Unchanged(key.clone()),
        HistoryComparison::Corrected(correction) => ItemResult::Corrected(correction),
        HistoryComparison::Conflict(conflict) => return Ok(blocked(conflict.into())),
    };
    Ok(Assessment {
        result,
        blockers: Vec::new(),
        proposed: None,
        suggested_columns: ColumnMatch::new(),
    })
}

fn blocked(cause: ReviewCause) -> Assessment {
    Assessment {
        result: needs_review([cause]),
        blockers: Vec::new(),
        proposed: None,
        suggested_columns: ColumnMatch::new(),
    }
}

pub(crate) fn needs_review(causes: impl IntoIterator<Item = ReviewCause>) -> ItemResult {
    ItemResult::NeedsReview(causes.into_iter().collect::<BTreeSet<_>>())
}

impl StatementGroup {
    pub(crate) fn pdf(&self) -> Option<(&Fingerprint, &StatementEvidence)> {
        self.sources
            .iter()
            .find_map(|source| match &source.content {
                SourceContent::Pdf(Ok(evidence)) => Some((&source.fingerprint, evidence)),
                _ => None,
            })
    }

    #[must_use]
    pub fn unknown_columns(&self) -> Option<&UnknownColumns> {
        self.sources
            .iter()
            .find_map(|source| match &source.content {
                SourceContent::Csv(Err(StatementProblem::UnknownColumns(columns))) => Some(columns),
                _ => None,
            })
    }
}
