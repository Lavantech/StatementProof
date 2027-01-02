use std::ops::RangeInclusive;

use statementproof_domain::ForeignDetails;

use crate::left_out::{
    SEPARATE_SIGNS, completed_proposal, left_out_of, named_beside_the_description,
    prints_another_rate,
};
use crate::printed_text::Place;
use crate::{Misread, Misreading, Mistake, PrintedPage, ProposedTransaction, UnreadPage};

pub(crate) fn misreadings_of_a_page(
    proposals: &[ProposedTransaction],
    unread: &UnreadPage<'_>,
    is_last_try: bool,
) -> Vec<Misreading> {
    let page = unread.page;
    (1..)
        .zip(proposals)
        .filter_map(|(position, proposal)| {
            let completed = completed_proposal(proposal, proposals, unread);
            let mistake = if shares_a_line(proposal, position, proposals) {
                Mistake::LinesUsedTwice
            } else if let Some(mistake) = mistake_in(proposal, &completed.proposal, page) {
                mistake
            } else if is_last_try {
                return None;
            } else {
                left_out_of(proposal, &completed, page)?
            };
            Some(Misreading {
                misread: Misread::Transaction {
                    page: page.number,
                    position,
                },
                mistake,
            })
        })
        .collect()
}

fn shares_a_line(
    proposal: &ProposedTransaction,
    position: usize,
    proposals: &[ProposedTransaction],
) -> bool {
    (1..).zip(proposals).any(|(other_position, other)| {
        other_position != position
            && other.first_line <= proposal.last_line
            && proposal.first_line <= other.last_line
    })
}

fn mistake_in(
    proposal: &ProposedTransaction,
    completed: &ProposedTransaction,
    page: &PrintedPage,
) -> Option<Mistake> {
    let lines = proposal.first_line..=proposal.last_line;
    if lines.is_empty() || proposal.first_line == 0 || proposal.last_line > page.lines.len() {
        return Some(Mistake::LinesNotOnPage);
    }
    let places = |text: &str| page.places_of(text, &lines);
    let dates: Vec<Vec<Place>> = [&proposal.transaction_date, &proposal.posting_date]
        .into_iter()
        .flatten()
        .map(|date| places(date))
        .collect();
    let are_dates_printed = match dates.as_slice() {
        [first, second] => first
            .iter()
            .any(|date| second.iter().any(|other| date != other)),
        _ => dates.iter().all(|date| !date.is_empty()),
    };
    if !are_dates_printed {
        return Some(Mistake::DateNotPrinted);
    }
    let amount = places(&proposal.amount);
    if amount.is_empty() {
        return Some(Mistake::AmountNotPrinted);
    }
    let is_a_sign_beside = SEPARATE_SIGNS
        .iter()
        .any(|sign| !places(&format!("{} {sign}", proposal.amount)).is_empty());
    if is_a_sign_beside {
        return Some(Mistake::SignLeftOut);
    }
    let beside: Vec<Place> = dates.into_iter().flatten().chain(amount).collect();
    let named = named_beside_the_description(proposal);
    let is_description_near = page
        .places_around(&proposal.description, &named, &lines)
        .into_iter()
        .any(|place| beside.iter().any(|other| place.is_beside(*other)));
    if !is_description_near {
        return Some(Mistake::DescriptionNotPrinted);
    }
    if !is_category_printed(proposal, page, &lines) {
        return Some(Mistake::CategoryNotPrinted);
    }
    if let Some(mistake) = mistake_in_foreign_details(proposal, page, &lines) {
        return Some(mistake);
    }
    let is_rate_left_out =
        completed.foreign.exchange_rate.is_none() && prints_another_rate(completed, page, &lines);
    is_rate_left_out.then_some(Mistake::ForeignDetailsLeftOut)
}

fn is_category_printed(
    proposal: &ProposedTransaction,
    page: &PrintedPage,
    lines: &RangeInclusive<usize>,
) -> bool {
    let Some(category) = &proposal.category else {
        return true;
    };
    let mut columns: Vec<(usize, &str)> = page.columns_on(lines).collect();
    let description = columns
        .iter()
        .position(|(_, column)| *column == proposal.description);
    if let Some(description) = description {
        columns.remove(description);
    }
    !category.is_empty() && fills_columns(category, &columns)
}

fn fills_columns(text: &str, columns: &[(usize, &str)]) -> bool {
    columns.iter().any(|(line, column)| {
        let rest = text.strip_prefix(column);
        let continues_below = || {
            let rest = rest?.strip_prefix(' ')?;
            let below = columns.partition_point(|(other, _)| other <= line);
            Some(fills_columns(rest, columns.get(below..)?))
        };
        rest == Some("") || continues_below().unwrap_or(false)
    })
}

fn mistake_in_foreign_details(
    proposal: &ProposedTransaction,
    page: &PrintedPage,
    lines: &RangeInclusive<usize>,
) -> Option<Mistake> {
    let ForeignDetails {
        amount,
        currency,
        exchange_rate,
    } = &proposal.foreign;
    let times_printed = |text: &String| page.places_of(text, lines).len();
    let is_the_charge = amount
        .as_ref()
        .is_some_and(|amount| *amount == proposal.amount && times_printed(amount) == 1);
    let are_all_printed = [amount, currency, exchange_rate]
        .into_iter()
        .flatten()
        .all(|text| times_printed(text) > 0);
    (is_the_charge || !are_all_printed).then_some(Mistake::ForeignDetailsNotPrinted)
}
