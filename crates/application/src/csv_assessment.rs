use crate::assessment::{blocked, blocked_by, record};
use crate::{
    Assessment, AssessmentRules, Confirmation, ConfirmedStatement, ExportBlocker,
    MissingPostingDates, OwnerDecisions, ParsedStatement, ReviewCause, StatementContents,
    StatementGroup, StatementKey, StatementRecords, StoreProblem, VerifiedStatement,
};

pub(crate) fn assess_csv(
    group: &StatementGroup,
    has_pdf_evidence: bool,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    let confirmed = decisions.statement_facts(&group.source_set());
    if !has_pdf_evidence && confirmed == ConfirmedStatement::default() {
        return Ok(blocked(ReviewCause::PdfMissing));
    }
    match verify(
        group,
        has_pdf_evidence,
        decisions,
        rules.missing_posting_dates,
    ) {
        Verification::Right(statement) => record_csv(statement, group, decisions, records),
        Verification::RightInBothDirections => Ok(blocked(ReviewCause::DirectionUnproven)),
        Verification::Wrong(blockers) => Ok(blocked_by(blockers, ReviewCause::from)),
        Verification::Unreadable => Ok(blocked(ReviewCause::SourceUnreadable)),
    }
}

enum Verification {
    Right(VerifiedStatement),
    RightInBothDirections,
    Wrong(Vec<ExportBlocker>),
    Unreadable,
}

fn verify(
    group: &StatementGroup,
    has_pdf_evidence: bool,
    decisions: &OwnerDecisions,
    missing_posting_dates: MissingPostingDates,
) -> Verification {
    let sources = group.source_set();
    let confirmed = decisions.statement_facts(&sources);
    let evidence = group.pdf().map(|(_, evidence)| evidence);
    if has_pdf_evidence && evidence.is_none() {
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
