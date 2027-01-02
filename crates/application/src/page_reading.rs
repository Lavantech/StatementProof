use statementproof_domain::{Currency, Fingerprint};

use crate::left_out::completed_proposal;
use crate::misread_page::misreadings_of_a_page;
use crate::{
    AssessmentRules, ItemResult, Misreading, PrintedPage, ProposalStore, ProposedPages,
    ProposedTransaction, ReviewCause, StatementIntake, StatementPdf, StatementRecords,
    StoreProblem, assess_pdf,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnreadPage<'a> {
    pub pdf: Fingerprint,
    pub page: &'a PrintedPage,
    pub(crate) currency: Option<Currency>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadingProblem {
    Misread(Vec<Misreading>),
    Store(StoreProblem),
}

pub fn unread_pages<'a>(
    statements: impl IntoIterator<Item = &'a StatementPdf>,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Vec<UnreadPage<'a>>, StoreProblem> {
    let decisions = records.decisions()?;
    let mut unread = Vec::new();
    for statement in statements {
        let pages = pages_without_a_reading(statement, records)?;
        if pages.is_empty() {
            continue;
        }
        let assessment = assess_pdf(statement, &decisions, rules, records)?;
        if waits_for_a_reading(&assessment.result) {
            unread.extend(pages);
        }
    }
    Ok(unread)
}

pub fn unread_pages_of<'a>(
    statement: &'a StatementPdf,
    result: &ItemResult,
    proposals: &impl ProposalStore,
) -> Result<Vec<UnreadPage<'a>>, StoreProblem> {
    if waits_for_a_reading(result) {
        pages_without_a_reading(statement, proposals)
    } else {
        Ok(Vec::new())
    }
}

pub fn record_reading(
    unread: &UnreadPage<'_>,
    proposals: &[ProposedTransaction],
    is_last_try: bool,
    store: &mut impl ProposalStore,
) -> Result<(), ReadingProblem> {
    let misreadings = misreadings_of_a_page(proposals, unread, is_last_try);
    if !misreadings.is_empty() {
        return Err(ReadingProblem::Misread(misreadings));
    }
    let completed: Vec<ProposedTransaction> = proposals
        .iter()
        .map(|proposal| completed_proposal(proposal, proposals, unread).proposal)
        .collect();
    match store.record_proposals(&unread.pdf, unread.page.number, &completed) {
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
    let confirmed = decision.statement.confirmations.len();
    decision
        .statement
        .confirmations
        .retain(|confirmation| !confirmation.is_about_the_reading());
    if decision.statement.confirmations.len() < confirmed {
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

fn pages_without_a_reading<'a>(
    statement: &'a StatementPdf,
    proposals: &impl ProposalStore,
) -> Result<Vec<UnreadPage<'a>>, StoreProblem> {
    let Ok(evidence) = &statement.evidence else {
        return Ok(Vec::new());
    };
    let pdf = statement.fingerprint;
    let read = proposals.pages_read(&pdf)?;
    let pages = evidence.text.pages.iter();
    Ok(pages
        .filter(|page| !read.contains(&page.number))
        .map(|page| UnreadPage {
            pdf,
            page,
            currency: evidence.currency.found().copied(),
        })
        .collect())
}

fn waits_for_a_reading(result: &ItemResult) -> bool {
    matches!(
        result,
        ItemResult::NeedsReview(causes) if causes.contains(&ReviewCause::PagesNotRead)
    )
}
