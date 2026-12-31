use statementproof_domain::Fingerprint;

use crate::misreading::misreadings_of_a_page;
use crate::{
    AssessmentRules, Confirmation, ItemResult, Misreading, PrintedPage, ProposalStore,
    ProposedPages, ProposedTransaction, ReviewCause, StatementIntake, StatementPdf,
    StatementRecords, StoreProblem, assess_pdf,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadPage {
    pub pdf: Fingerprint,
    pub page: PrintedPage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingProblem {
    Misread(Vec<Misreading>),
    Store(StoreProblem),
}

pub fn unread_pages(
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Vec<UnreadPage>, StoreProblem> {
    let decisions = records.decisions()?;
    let mut unread = Vec::new();
    for statement in &intake.statements {
        let assessment = assess_pdf(statement, &decisions, rules, records)?;
        unread.extend(unread_pages_of(statement, &assessment.result, records)?);
    }
    Ok(unread)
}

pub fn unread_pages_of(
    statement: &StatementPdf,
    result: &ItemResult,
    proposals: &impl ProposalStore,
) -> Result<Vec<UnreadPage>, StoreProblem> {
    let (true, Ok(evidence)) = (waits_for_a_reading(result), &statement.evidence) else {
        return Ok(Vec::new());
    };
    let known = proposals.proposals(&statement.fingerprint)?;
    let pages = evidence.text.pages.iter();
    Ok(pages
        .filter(|page| !known.contains_key(&page.number))
        .map(|page| UnreadPage {
            pdf: statement.fingerprint,
            page: page.clone(),
        })
        .collect())
}

pub fn record_reading(
    unread: &UnreadPage,
    proposals: &[ProposedTransaction],
    store: &mut impl ProposalStore,
) -> Result<(), ReadingProblem> {
    let misreadings = misreadings_of_a_page(proposals, &unread.page);
    if !misreadings.is_empty() {
        return Err(ReadingProblem::Misread(misreadings));
    }
    match store.record_proposals(&unread.pdf, unread.page.number, proposals) {
        Ok(()) | Err(StoreProblem::ChangedMeanwhile) => Ok(()),
        Err(problem) => Err(ReadingProblem::Store(problem)),
    }
}

pub fn discard_wrong_reading<S: StatementRecords>(
    pdf: &Fingerprint,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &mut S,
) -> Result<bool, StoreProblem> {
    let decisions = store.decisions()?;
    let Some(statement) = intake.statement(pdf) else {
        return Ok(false);
    };
    let assessment = assess_pdf(statement, &decisions, rules, store)?;
    let is_wrong = matches!(assessment.result, ItemResult::NeedsReview(_))
        && !waits_for_a_reading(&assessment.result);
    if !is_wrong || store.proposals(pdf)?.is_empty() {
        return Ok(false);
    }
    let mut decision = decisions.next(pdf);
    let was_about_this_reading = decision
        .statement
        .confirmations
        .remove(&Confirmation::Direction);
    if was_about_this_reading {
        store.record_decision(&decision)?;
    }
    store.discard_proposals(pdf)?;
    Ok(true)
}

pub(crate) fn proposals_of_every_page(
    pdf: &Fingerprint,
    pages: &[PrintedPage],
    store: &impl ProposalStore,
) -> Result<Option<ProposedPages>, StoreProblem> {
    let mut known = store.proposals(pdf)?;
    let numbers = pages.iter().map(|page| page.number);
    Ok(numbers
        .map(|number| Some((number, known.remove(&number)?)))
        .collect())
}

fn waits_for_a_reading(result: &ItemResult) -> bool {
    matches!(
        result,
        ItemResult::NeedsReview(causes) if causes.contains(&ReviewCause::PagesNotRead)
    )
}
