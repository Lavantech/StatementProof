use crate::ai_reading::proposals_of_every_page;
use crate::assessment::{blocked, blocked_by, decided, record};
use crate::reconciliation::unusable_facts;
use crate::{
    Assessment, AssessmentRules, Evidence, ExportBlocker, ItemResult, OwnerDecisions,
    RecordedStatement, ReviewCause, StatementEvidence, StatementGroup, StatementHistory,
    StatementRecords, StoreProblem, VerifiedStatement,
};

pub(crate) fn assess_pdf(
    group: &StatementGroup,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    let Some((pdf, evidence)) = group.pdf() else {
        return Ok(blocked(ReviewCause::SourceUnreadable));
    };
    let evidence = &decisions
        .statement_facts(&group.source_set())
        .fill_gaps(evidence);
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
    let (Some(account), Some(period)) = (evidence.account.found(), evidence.period.found()) else {
        return Ok(None);
    };
    let recorded = history.statements_sharing_days(account, *period)?;
    Ok(recorded.into_iter().find(|recorded| {
        let key = &recorded.revision.key;
        key.period == *period && does_not_differ(&evidence.currency, key.currency)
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
