use std::collections::BTreeSet;

use syncengine_domain::ExtractionPlan;

use crate::{
    ConfirmedStatement, ExportBlocker, HistoryComparison, ItemResult, MissingPostingDates,
    ReviewCause, StatementGroup, StatementHistory, StoreProblem, VerifiedStatement,
    compare_with_history,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    pub result: ItemResult,
    pub blockers: Vec<ExportBlocker>,
}

pub fn assess_group(
    group: &StatementGroup,
    confirmed: &ConfirmedStatement,
    missing_posting_dates: MissingPostingDates,
    history: &impl StatementHistory,
) -> Result<Assessment, StoreProblem> {
    let cause = match group.plan {
        ExtractionPlan::Csv { has_pdf_evidence } => {
            let is_confirmed = *confirmed != ConfirmedStatement::default();
            if has_pdf_evidence || is_confirmed {
                return match verify(group, confirmed, missing_posting_dates) {
                    Some(Ok(statement)) => record(statement, history),
                    Some(Err(blockers)) => Ok(Assessment {
                        result: needs_review(blockers.iter().copied().map(ReviewCause::from)),
                        blockers,
                    }),
                    None => Ok(blocked(ReviewCause::SourceUnreadable)),
                };
            }
            ReviewCause::PdfMissing
        }
        ExtractionPlan::PdfOnly => ReviewCause::AiNeeded,
        ExtractionPlan::Review(reason) => reason.into(),
    };
    Ok(blocked(cause))
}

fn verify(
    group: &StatementGroup,
    confirmed: &ConfirmedStatement,
    missing_posting_dates: MissingPostingDates,
) -> Option<Result<VerifiedStatement, Vec<ExportBlocker>>> {
    let contents = || group.sources.iter().map(|source| &source.content);
    let statement = contents().find_map(|content| content.statement())?;
    let evidence = contents().find_map(|content| content.evidence());
    let is_paired = matches!(
        group.plan,
        ExtractionPlan::Csv {
            has_pdf_evidence: true
        }
    );
    match evidence {
        Some(evidence) => Some(VerifiedStatement::verify(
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
    })
}

fn blocked(cause: ReviewCause) -> Assessment {
    Assessment {
        result: needs_review([cause]),
        blockers: Vec::new(),
    }
}

fn needs_review(causes: impl IntoIterator<Item = ReviewCause>) -> ItemResult {
    ItemResult::NeedsReview(causes.into_iter().collect::<BTreeSet<_>>())
}
