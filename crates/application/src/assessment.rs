use std::collections::BTreeSet;

use statementproof_domain::{ExtractionPlan, Fingerprint};

use crate::ai_reading::proposals_of_every_page;
use crate::column_matching::suggest_match;
use crate::reconciliation::unusable_facts;
use crate::statement_history::repeats_a_bank_id;
use crate::{
    ColumnMatch, ColumnMatchStore, ColumnMatcher, Confirmation, ConfirmedStatement, DecisionStore,
    Evidence, ExportBlocker, HistoryComparison, ItemResult, MissingPostingDates, OwnerDecisions,
    ParsedStatement, ProposalReader, ProposalStore, RecordedStatement, ReviewCause, SourceContent,
    StatementContents, StatementEvidence, StatementGroup, StatementHistory, StatementKey,
    StatementProblem, StoreProblem, TransactionProposer, UnknownColumns, VerifiedStatement,
    compare_with_history,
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
    let confirmed = &decisions.statement_facts(&group.source_set());
    match group.plan {
        ExtractionPlan::Csv { has_pdf_evidence } => {
            let is_confirmed = *confirmed != ConfirmedStatement::default();
            if !has_pdf_evidence && !is_confirmed {
                return Ok(blocked(ReviewCause::PdfMissing));
            }
            match verify(group, decisions, rules.missing_posting_dates) {
                Verification::Right(statement) => record_csv(statement, group, decisions, records),
                Verification::RightInBothDirections => Ok(blocked(ReviewCause::DirectionUnproven)),
                Verification::Wrong(blockers) => Ok(blocked_by(blockers, ReviewCause::from)),
                Verification::Unreadable => Ok(blocked(ReviewCause::SourceUnreadable)),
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

enum Verification {
    Right(VerifiedStatement),
    RightInBothDirections,
    Wrong(Vec<ExportBlocker>),
    Unreadable,
}

fn verify(
    group: &StatementGroup,
    decisions: &OwnerDecisions,
    missing_posting_dates: MissingPostingDates,
) -> Verification {
    let sources = group.source_set();
    let confirmed = decisions.statement_facts(&sources);
    let evidence = group.pdf().map(|(_, evidence)| evidence);
    let is_paired = matches!(
        group.plan,
        ExtractionPlan::Csv {
            has_pdf_evidence: true
        }
    );
    if is_paired && evidence.is_none() {
        return Verification::Unreadable;
    }
    let readings: Vec<&ParsedStatement> = group
        .sources
        .iter()
        .flat_map(|source| source.content.readings(decisions.source_sign(&sources)))
        .collect();
    let (right, wrong): (Vec<_>, Vec<_>) = readings
        .iter()
        .map(|reading| match evidence {
            Some(evidence) => VerifiedStatement::verify(
                reading,
                &confirmed.fill_gaps(evidence),
                missing_posting_dates,
            ),
            None => {
                VerifiedStatement::verify_without_pdf(reading, &confirmed, missing_posting_dates)
            }
        })
        .partition(Result::is_ok);
    let mut right = right.into_iter().flatten();
    match (right.next(), right.next()) {
        (Some(one), Some(other)) if one != other => Verification::RightInBothDirections,
        (Some(only), None)
            if readings.len() > 1 && may_be_reversed(only.contents(), &confirmed) =>
        {
            Verification::RightInBothDirections
        }
        (Some(statement), _) => Verification::Right(statement),
        (None, _) => wrong
            .into_iter()
            .filter_map(Result::err)
            .min_by_key(Vec::len)
            .map_or(Verification::Unreadable, Verification::Wrong),
    }
}

fn may_be_reversed(contents: &StatementContents, confirmed: &ConfirmedStatement) -> bool {
    let are_balances_typed =
        confirmed.opening_balance.is_some() || confirmed.closing_balance.is_some();
    let count = |is_counted: fn(i64) -> bool| {
        let cents = contents.transactions.iter().map(|row| row.amount.cents());
        cents.filter(|cents| is_counted(*cents)).count()
    };
    are_balances_typed && count(|cents| cents < 0) <= count(|cents| cents > 0)
}

fn assess_pdf(
    pdf: &Fingerprint,
    evidence: &StatementEvidence,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    if let Some(recorded) = find_recorded(evidence, records)? {
        if recorded.details.is_none() {
            return Ok(blocked(ReviewCause::DetailsForgotten));
        }
        if has_the_same_balances(&recorded, evidence) {
            return Ok(decided(ItemResult::Unchanged(recorded.revision.key)));
        }
    }
    let Some(proposals) = proposals_of_every_page(pdf, &evidence.text.pages, records)? else {
        return Ok(blocked(match rules.ai {
            Some(_) => ReviewCause::AiReadingUnfinished,
            None => ReviewCause::AiNeeded,
        }));
    };
    let Some(currency) = evidence.currency.found() else {
        return Ok(blocked_by(unusable_values(evidence), about_proposals));
    };
    let proposed = rules
        .proposals
        .read_proposals(evidence, *currency, &proposals);
    let verified =
        VerifiedStatement::verify_proposals(&proposed, evidence, rules.missing_posting_dates);
    let assessment = match verified {
        Ok(statement) => record(statement, records)?,
        Err(blockers) => blocked_by(blockers, about_proposals),
    };
    Ok(Assessment {
        proposed: Some(proposed),
        ..assessment
    })
}

fn find_recorded(
    evidence: &StatementEvidence,
    history: &impl StatementHistory,
) -> Result<Option<RecordedStatement>, StoreProblem> {
    Ok(history.statements()?.into_iter().find(|recorded| {
        let key = &recorded.revision.key;
        evidence.account.found() == Some(&key.account)
            && evidence.period.found() == Some(&key.period)
            && does_not_differ(&evidence.currency, key.currency)
    }))
}

fn has_the_same_balances(recorded: &RecordedStatement, evidence: &StatementEvidence) -> bool {
    does_not_differ(&evidence.opening_balance, recorded.opening_balance)
        && does_not_differ(&evidence.closing_balance, recorded.closing_balance)
}

fn does_not_differ<T: PartialEq>(evidence: &Evidence<T>, recorded: T) -> bool {
    evidence.found().is_none_or(|found| *found == recorded)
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
        ReviewCause::CsvRowNotOnPdf => ReviewCause::AiRowNotOnPdf,
        cause => cause,
    }
}

fn blocked_by(
    blockers: Vec<ExportBlocker>,
    cause_of: fn(ExportBlocker) -> ReviewCause,
) -> Assessment {
    Assessment {
        blockers: blockers.clone(),
        ..decided(needs_review(blockers.into_iter().map(cause_of)))
    }
}

fn record_csv(
    statement: VerifiedStatement,
    group: &StatementGroup,
    decisions: &OwnerDecisions,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    let sources = group.source_set();
    let confirmed = decisions.statement_facts(&sources);
    if decisions.rests_on_answered_columns(&sources)
        && !confirmed.confirmations.contains(&Confirmation::Direction)
        && is_right_in_both_directions(statement.contents())
    {
        return Ok(blocked(ReviewCause::DirectionUnproven));
    }
    let statement = if confirmed.confirmations.contains(&Confirmation::NoBankIds) {
        statement.without_bank_ids()
    } else {
        statement
    };
    let contents = statement.contents();
    let is_of_another_account = |earlier: &StatementKey| {
        earlier.account != contents.key.account && earlier.period.overlaps(contents.key.period)
    };
    let was_of_another_account = records
        .recorded_from(&sources)?
        .iter()
        .any(is_of_another_account);
    if was_of_another_account
        && !confirmed
            .confirmations
            .contains(&Confirmation::AnotherAccount)
    {
        return Ok(blocked(ReviewCause::RecordedForAnotherAccount));
    }
    record(statement, records)
}

fn is_right_in_both_directions(contents: &StatementContents) -> bool {
    contents.opening_balance == contents.closing_balance
        && contents
            .transactions
            .iter()
            .any(|transaction| transaction.amount.cents() != 0)
}

fn record(
    statement: VerifiedStatement,
    history: &impl StatementHistory,
) -> Result<Assessment, StoreProblem> {
    let key = &statement.contents().key;
    let recorded = history.statements_of(&key.account, key.currency)?;
    Ok(match compare_with_history(&statement, &recorded) {
        HistoryComparison::Unchanged => decided(ItemResult::Unchanged(key.clone())),
        HistoryComparison::Conflict(conflict) => blocked(conflict.into()),
        HistoryComparison::New | HistoryComparison::Corrected(_)
            if repeats_a_bank_id(statement.contents(), &recorded) =>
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

fn decided(result: ItemResult) -> Assessment {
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
