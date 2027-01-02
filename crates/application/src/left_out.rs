use std::ops::RangeInclusive;

use crate::foreign_details::{Completed, complete_foreign_details, names_an_exchange_rate};
use crate::{Mistake, PrintedPage, ProposedTransaction, UnreadPage};

const MOST_LINES_BELOW: usize = 3;
pub(crate) const SEPARATE_SIGNS: [&str; 5] = ["CR", "Cr", "-", "–", "−"];

pub(crate) fn completed_proposal(
    proposal: &ProposedTransaction,
    proposals: &[ProposedTransaction],
    unread: &UnreadPage<'_>,
) -> Completed {
    let below = free_lines_below(proposal, proposals, unread.page);
    complete_foreign_details(proposal, &below, unread)
}

pub(crate) fn left_out_of(
    proposal: &ProposedTransaction,
    completed: &Completed,
    page: &PrintedPage,
) -> Option<Mistake> {
    if completed.is_ambiguous {
        return Some(Mistake::ForeignDetailsLeftOut);
    }
    let named = named_beside_the_description(&completed.proposal);
    let lines = proposal.first_line..=proposal.last_line;
    let is_cut_short = !page.fills_its_columns(&proposal.description, &named, &lines);
    is_cut_short.then_some(Mistake::DescriptionCutShort)
}

pub(crate) fn named_beside_the_description(proposal: &ProposedTransaction) -> Vec<&str> {
    [
        &proposal.transaction_date,
        &proposal.posting_date,
        &proposal.category,
        &proposal.foreign.amount,
        &proposal.foreign.currency,
        &proposal.foreign.exchange_rate,
    ]
    .into_iter()
    .flatten()
    .chain([&proposal.amount])
    .map(String::as_str)
    .collect()
}

pub(crate) fn prints_another_rate(
    proposal: &ProposedTransaction,
    page: &PrintedPage,
    lines: &RangeInclusive<usize>,
) -> bool {
    let mut named = named_beside_the_description(proposal);
    named.push(&proposal.description);
    let has_a_digit = |word: &str| word.contains(|letter: char| letter.is_ascii_digit());
    page.lines_with_other_words(&named, lines, has_a_digit)
        .into_iter()
        .filter_map(|line| page.lines.get(line.checked_sub(1)?))
        .any(|line| names_an_exchange_rate(line))
}

fn free_lines_below(
    proposal: &ProposedTransaction,
    proposals: &[ProposedTransaction],
    page: &PrintedPage,
) -> RangeInclusive<usize> {
    let is_free = |line: &usize| {
        let mut others = proposals.iter();
        !others.any(|other| (other.first_line..=other.last_line).contains(line))
    };
    let below = proposal.last_line.saturating_add(1);
    let last = (below..=page.lines.len())
        .take(MOST_LINES_BELOW)
        .take_while(is_free)
        .last();
    below..=last.unwrap_or(proposal.last_line)
}
