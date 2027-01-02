use std::collections::BTreeSet;

use statementproof_domain::Currency;

use crate::page_reading::proposals_of_every_page;
use crate::reconciliation::rows_of_unproven_direction;
use crate::statement_history::repeats_a_bank_id;
use crate::{
    Confirmation, ConfirmedStatement, Correction, DecisionStore, Evidence, Finding,
    HistoryComparison, MissingPostingDates, NoEvidence, OwnerDecisions, ProposalReader,
    ProposalStore, ProposedRow, RecordedBalances, ReviewCause, StatementEvidence, StatementHistory,
    StatementKey, StatementPdf, StoreProblem, VerifiedStatement, compare_with_history,
};

pub trait StatementRecords: StatementHistory + DecisionStore + ProposalStore {}

impl<S: StatementHistory + DecisionStore + ProposalStore> StatementRecords for S {}

#[derive(Clone, Copy)]
pub struct AssessmentRules<'a> {
    pub missing_posting_dates: MissingPostingDates,
    pub proposals: &'a dyn ProposalReader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemResult {
    New(VerifiedStatement),
    Unchanged(StatementKey),
    Corrected(Correction),
    NeedsReview(BTreeSet<ReviewCause>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    pub result: ItemResult,
    pub findings: Vec<Finding>,
    pub proposed: Vec<ProposedRow>,
}

pub fn assess_pdf(
    pdf: &StatementPdf,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    let evidence = match &pdf.evidence {
        Ok(evidence) => evidence,
        Err(NoEvidence::AlreadyRecorded(key)) => {
            return Ok(decided(ItemResult::Unchanged(key.clone())));
        }
        Err(NoEvidence::Problem(problem)) => return Ok(blocked((*problem).into())),
    };
    let confirmed = decisions.confirmed(&pdf.fingerprint);
    let mut evidence = confirmed.fill_gaps(evidence);
    if evidence.currency == Evidence::NotFound
        && let Some(value) = currency_of_the_card(&evidence, records)?
    {
        evidence.to_mut().currency = Evidence::Confirmed { value };
    }
    let evidence = &*evidence;
    if let Some(recorded) = find_recorded(evidence, records)? {
        if recorded.is_forgotten {
            return Ok(blocked(ReviewCause::DetailsForgotten));
        }
        if has_the_same_balances(&recorded, evidence) {
            return Ok(decided(ItemResult::Unchanged(recorded.revision.key)));
        }
    }
    let pages = &evidence.text.pages;
    let Some(proposals) = proposals_of_every_page(&pdf.fingerprint, pages, records)? else {
        return Ok(blocked(ReviewCause::PagesNotRead));
    };
    let proposed = rules.proposals.read_proposals(evidence, &proposals);
    let unproven = if confirmed.confirmations.contains(&Confirmation::Direction) {
        Vec::new()
    } else {
        rows_of_unproven_direction(&proposed, &evidence.entries)
    };
    let assessment =
        match VerifiedStatement::verify(&proposed, evidence, rules.missing_posting_dates) {
            Err(findings) => blocked_by(findings),
            Ok(_) if !unproven.is_empty() => blocked_by(unproven),
            Ok(_) if is_an_unconfirmed_scan(evidence, &confirmed) => {
                blocked_by(vec![Finding::ScanNotConfirmed])
            }
            Ok(statement) if confirmed.confirmations.contains(&Confirmation::NoBankIds) => {
                record(statement.without_bank_ids(), records)?
            }
            Ok(statement) => record(statement, records)?,
        };
    Ok(Assessment {
        proposed,
        ..assessment
    })
}

fn is_an_unconfirmed_scan(evidence: &StatementEvidence, confirmed: &ConfirmedStatement) -> bool {
    evidence.is_scanned && !confirmed.confirmations.contains(&Confirmation::Scan)
}

fn currency_of_the_card(
    evidence: &StatementEvidence,
    history: &impl StatementHistory,
) -> Result<Option<Currency>, StoreProblem> {
    let Some(account) = evidence.account.found() else {
        return Ok(None);
    };
    let currencies = history.recorded_currencies(account)?;
    Ok(currencies
        .first()
        .copied()
        .filter(|_| currencies.len() == 1))
}

fn find_recorded(
    evidence: &StatementEvidence,
    history: &impl StatementHistory,
) -> Result<Option<RecordedBalances>, StoreProblem> {
    let (Some(account), Some(period)) = (evidence.account.found(), evidence.period.found()) else {
        return Ok(None);
    };
    let recorded = history.balances_sharing_days(account, *period)?;
    Ok(recorded.into_iter().find(|recorded| {
        let key = &recorded.revision.key;
        key.period == *period && does_not_differ(&evidence.currency, key.currency)
    }))
}

fn has_the_same_balances(recorded: &RecordedBalances, evidence: &StatementEvidence) -> bool {
    does_not_differ(&evidence.opening_balance, recorded.opening_balance)
        && does_not_differ(&evidence.closing_balance, recorded.closing_balance)
}

fn does_not_differ<T: PartialEq>(evidence: &Evidence<T>, recorded: T) -> bool {
    evidence.found().is_none_or(|found| *found == recorded)
}

fn record(
    statement: VerifiedStatement,
    history: &impl StatementHistory,
) -> Result<Assessment, StoreProblem> {
    let key = &statement.contents().key;
    Ok(match compare_with_history(&statement, history)? {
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

fn blocked_by(findings: Vec<Finding>) -> Assessment {
    let causes = findings.iter().copied().map(ReviewCause::from);
    Assessment {
        findings: findings.clone(),
        ..decided(needs_review(causes))
    }
}

fn blocked(cause: ReviewCause) -> Assessment {
    decided(needs_review([cause]))
}

fn decided(result: ItemResult) -> Assessment {
    Assessment {
        result,
        findings: Vec::new(),
        proposed: Vec::new(),
    }
}

fn needs_review(causes: impl IntoIterator<Item = ReviewCause>) -> ItemResult {
    ItemResult::NeedsReview(causes.into_iter().collect::<BTreeSet<_>>())
}
