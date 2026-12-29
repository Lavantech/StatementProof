use std::collections::BTreeSet;

use syncengine_domain::{ExtractionPlan, Fingerprint};

use crate::{
    AiProblem, AssessmentRules, DecisionStore, ItemResult, PrintedPage, ProposalStore,
    ProposedTransaction, SourceSet, StatementHistory, StatementIntake, StoreProblem,
    TransactionProposer, assess_group,
};

const TRIES_FOR_A_USABLE_ANSWER: usize = 2;

pub fn discard_wrong_reading<S: DecisionStore + StatementHistory + ProposalStore>(
    sources: &SourceSet,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &mut S,
) -> Result<(), StoreProblem> {
    let decisions = store.decisions()?;
    let pdf_alone = intake
        .groups
        .iter()
        .find(|group| group.plan == ExtractionPlan::PdfOnly && group.source_set() == *sources);
    let (Some(_), Some(group)) = (rules.ai, pdf_alone) else {
        return Ok(());
    };
    let assessment = assess_group(group, &decisions.statement_facts(sources), rules, store)?;
    match (assessment.result, group.pdf()) {
        (ItemResult::NeedsReview(_), Some((pdf, _))) => store.discard_proposals(pdf),
        _ => Ok(()),
    }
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
        match propose_printed(page, ai) {
            Ok(proposals) => store.record_proposals(pdf, page.number, &proposals)?,
            Err(problem) => return Ok(Err(problem)),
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

fn propose_printed(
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
    let mut used_amounts = BTreeSet::new();
    proposals.iter().all(|proposal| {
        let lines = proposal.first_line..=proposal.last_line;
        let dates = [&proposal.transaction_date, &proposal.posting_date];
        let mut texts = dates
            .into_iter()
            .flatten()
            .chain([&proposal.description, &proposal.amount]);
        texts.all(|text| !page.places_of(text, &lines).is_empty())
            && page
                .places_of(&proposal.amount, &lines)
                .into_iter()
                .any(|place| used_amounts.insert(place))
    })
}
