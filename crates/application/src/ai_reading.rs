use std::collections::BTreeSet;

use syncengine_domain::{ExtractionPlan, Fingerprint};

use crate::{
    AiProblem, AiReaders, AssessmentRules, ColumnMatch, ColumnMatchStore, ColumnMatcher,
    ItemResult, PrintedPage, ProposalStore, ProposedTransaction, SourceSet, StatementField,
    StatementGroup, StatementIntake, StatementRecords, StoreProblem, TransactionProposer,
    assess_group,
};

const TRIES_FOR_A_USABLE_ANSWER: usize = 2;

pub fn discard_wrong_reading<S: StatementRecords>(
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

pub(crate) fn read_with_ai(
    group: &StatementGroup,
    ai: AiReaders<'_>,
    store: &mut (impl ProposalStore + ColumnMatchStore),
) -> Result<Result<(), AiProblem>, StoreProblem> {
    match (group.unknown_columns(), group.pdf()) {
        (Some(columns), _) => propose_match(&columns.names(), ai.columns, store),
        (None, Some((pdf, evidence))) => {
            read_missing_pages(pdf, &evidence.text.pages, ai.pages, store)
        }
        (None, None) => Ok(Ok(())),
    }
}

fn propose_match(
    names: &[String],
    ai: &dyn ColumnMatcher,
    store: &mut impl ColumnMatchStore,
) -> Result<Result<(), AiProblem>, StoreProblem> {
    let proposed = ask_until_usable(
        || ai.match_columns(names),
        |proposed| is_a_match(proposed, names),
    );
    match proposed {
        Ok(proposed) => store.record_proposed_match(names, &proposed).map(Ok),
        Err(problem) => Ok(Err(problem)),
    }
}

fn is_a_match(proposed: &ColumnMatch, names: &[String]) -> bool {
    let mut used = BTreeSet::new();
    proposed.len() == names.len()
        && proposed
            .iter()
            .flatten()
            .all(|field| *field != StatementField::TransactionId && used.insert(*field))
}

fn read_missing_pages(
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
        let proposals = ask_until_usable(|| ai.propose(page), |answer| are_printed(answer, page));
        match proposals {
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

fn ask_until_usable<T>(
    ask: impl Fn() -> Result<T, AiProblem>,
    is_usable: impl Fn(&T) -> bool,
) -> Result<T, AiProblem> {
    for _ in 0..TRIES_FOR_A_USABLE_ANSWER {
        match ask() {
            Ok(answer) if is_usable(&answer) => return Ok(answer),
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
