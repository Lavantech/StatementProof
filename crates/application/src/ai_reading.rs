use statementproof_domain::Fingerprint;

use crate::printed_text::Place;
use crate::{
    AiProblem, AssessmentRules, Confirmation, ItemResult, PrintedPage, ProposalStore,
    ProposedTransaction, StatementIntake, StatementRecords, StoreProblem, TransactionProposer,
    assess_pdf,
};

const TRIES_FOR_A_USABLE_ANSWER: usize = 2;
const SEPARATE_SIGNS: [&str; 5] = ["CR", "Cr", "-", "–", "−"];

pub fn discard_wrong_reading<S: StatementRecords>(
    pdf: &Fingerprint,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &mut S,
) -> Result<bool, StoreProblem> {
    let decisions = store.decisions()?;
    let (Some(_), Some(statement)) = (rules.ai, intake.statement(pdf)) else {
        return Ok(false);
    };
    let assessment = assess_pdf(statement, &decisions, rules, store)?;
    let is_wrong = matches!(assessment.result, ItemResult::NeedsReview(_));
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

pub(crate) fn read_missing_pages(
    pdf: &Fingerprint,
    pages: &[PrintedPage],
    ai: &dyn TransactionProposer,
    store: &mut impl ProposalStore,
) -> Result<Result<(), AiProblem>, StoreProblem> {
    let known = store.proposals(pdf)?;
    for page in pages {
        if known.contains_key(&page.number) {
            continue;
        }
        let proposals = match ask_until_usable(page, ai) {
            Ok(proposals) => proposals,
            Err(problem) => return Ok(Err(problem)),
        };
        match store.record_proposals(pdf, page.number, &proposals) {
            Ok(()) | Err(StoreProblem::ChangedMeanwhile) => {}
            Err(problem) => return Err(problem),
        }
    }
    Ok(Ok(()))
}

pub(crate) fn proposals_of_every_page(
    pdf: &Fingerprint,
    pages: &[PrintedPage],
    store: &impl ProposalStore,
) -> Result<Option<Vec<ProposedTransaction>>, StoreProblem> {
    let mut known = store.proposals(pdf)?;
    let proposals: Option<Vec<_>> = pages
        .iter()
        .map(|page| known.remove(&page.number))
        .collect();
    Ok(proposals.map(|pages| pages.concat()))
}

fn ask_until_usable(
    page: &PrintedPage,
    ai: &dyn TransactionProposer,
) -> Result<Vec<ProposedTransaction>, AiProblem> {
    for _ in 0..TRIES_FOR_A_USABLE_ANSWER {
        match ai.propose(page) {
            Ok(proposals) if are_printed(&proposals, page) => return Ok(proposals),
            Ok(_) | Err(AiProblem::AnswerUnusable) => {}
            Err(problem) => return Err(problem),
        }
    }
    Err(AiProblem::AnswerUnusable)
}

fn are_printed(proposals: &[ProposedTransaction], page: &PrintedPage) -> bool {
    let mut lines: Vec<(usize, usize)> = proposals
        .iter()
        .map(|proposal| (proposal.first_line, proposal.last_line))
        .collect();
    lines.sort_unstable();
    let share_no_line = lines
        .iter()
        .zip(lines.iter().skip(1))
        .all(|((_, last), (next, _))| last < next);
    share_no_line && proposals.iter().all(|proposal| is_printed(proposal, page))
}

fn is_printed(proposal: &ProposedTransaction, page: &PrintedPage) -> bool {
    let lines = proposal.first_line..=proposal.last_line;
    let places = |text: &String| page.places_of(text, &lines);
    let dates: Vec<Vec<Place>> = [&proposal.transaction_date, &proposal.posting_date]
        .into_iter()
        .flatten()
        .map(places)
        .collect();
    let are_dates_printed = match dates.as_slice() {
        [first, second] => first
            .iter()
            .any(|date| second.iter().any(|other| date != other)),
        _ => dates.iter().all(|date| !date.is_empty()),
    };
    let amount = places(&proposal.amount);
    let beside: Vec<Place> = dates.into_iter().flatten().chain(amount.clone()).collect();
    let is_description_near = places(&proposal.description)
        .into_iter()
        .any(|place| beside.iter().any(|other| place.is_beside(*other)));
    let keeps_its_sign = SEPARATE_SIGNS
        .iter()
        .all(|sign| places(&format!("{} {sign}", proposal.amount)).is_empty());
    are_dates_printed && !amount.is_empty() && is_description_near && keeps_its_sign
}
