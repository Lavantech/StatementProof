use crate::{
    Assessment, AssessmentRules, NoEvidence, OwnerDecisions, StatementIntake, StatementPdf,
    StatementRecords, StatementReview, StoreProblem, assess_pdf,
};

const MOST_LOOKS_AT_A_STATEMENT: usize = 5;

pub fn process_statements(
    intake: StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &mut impl StatementRecords,
) -> Result<StatementReview, StoreProblem> {
    let decisions = store.decisions()?;
    StatementReview::of(intake, &decisions, |pdf| {
        record_when_proven(pdf, &decisions, rules, store)
    })
}

fn record_when_proven(
    pdf: &StatementPdf,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    store: &mut impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    for _ in 0..MOST_LOOKS_AT_A_STATEMENT {
        match assess_and_record(pdf, decisions, rules, store) {
            Err(StoreProblem::ChangedMeanwhile) => {}
            looked_at => return looked_at,
        }
    }
    Err(StoreProblem::ChangedMeanwhile)
}

fn assess_and_record(
    pdf: &StatementPdf,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    store: &mut impl StatementRecords,
) -> Result<Assessment, StoreProblem> {
    let assessment = assess_pdf(pdf, decisions, rules, store)?;
    if !matches!(pdf.evidence, Err(NoEvidence::AlreadyRecorded(_))) {
        store.record_result(&pdf.fingerprint, &assessment.result)?;
    }
    Ok(assessment)
}
