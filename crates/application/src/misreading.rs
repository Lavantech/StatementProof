use std::ops::RangeInclusive;

use statementproof_domain::{Fingerprint, ForeignDetails};
use strum::{EnumIter, IntoStaticStr};

use crate::printed_text::Place;
use crate::{
    AssessmentRules, Finding, PrintedPage, ProposedPages, ProposedTransaction, StatementIntake,
    StatementRecords, StoreProblem, assess_pdf,
};

const NAMES_OF_AN_EXCHANGE_RATE: [&str; 2] = ["exchange rate", "taux de change"];
const SEPARATE_SIGNS: [&str; 5] = ["CR", "Cr", "-", "–", "−"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Misreading {
    pub misread: Misread,
    pub mistake: Mistake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Misread {
    Transaction { page: usize, position: usize },
    Line { page: usize, line: usize },
    Statement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum Mistake {
    LinesNotOnPage,
    LinesUsedTwice,
    DateNotPrinted,
    DescriptionNotPrinted,
    AmountNotPrinted,
    CategoryNotPrinted,
    ForeignDetailsNotPrinted,
    ExchangeRateLeftOut,
    SignLeftOut,
    TransactionLeftOut,
    ValueUnclear,
    NotATransaction,
    DoesNotAddUp,
}

impl Mistake {
    #[must_use]
    pub fn code(self) -> &'static str {
        self.into()
    }
}

pub fn find_misreadings(
    pdf: &Fingerprint,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<Vec<Misreading>, StoreProblem> {
    let Some(statement) = intake.statement(pdf) else {
        return Ok(Vec::new());
    };
    let assessment = assess_pdf(statement, &records.decisions()?, rules, records)?;
    let proposals = records.proposals(pdf)?;
    Ok(assessment
        .findings
        .into_iter()
        .filter_map(|finding| misreading_behind(finding, &proposals))
        .collect())
}

pub(crate) fn misreadings_of_a_page(
    proposals: &[ProposedTransaction],
    page: &PrintedPage,
) -> Vec<Misreading> {
    (1..)
        .zip(proposals)
        .filter_map(|(position, proposal)| {
            let mistake = if shares_a_line(proposal, position, proposals) {
                Mistake::LinesUsedTwice
            } else {
                mistake_in(proposal, page)?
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

fn misreading_behind(finding: Finding, proposals: &ProposedPages) -> Option<Misreading> {
    let (misread, mistake) = match finding {
        Finding::RowUnread { row } => (place_of_row(row, proposals)?, Mistake::ValueUnclear),
        Finding::RowNotOnPdf { row } => (place_of_row(row, proposals)?, Mistake::NotATransaction),
        Finding::EntryNotRead { page, line } => {
            (Misread::Line { page, line }, Mistake::TransactionLeftOut)
        }
        Finding::BalanceChangeDiffers => (Misread::Statement, Mistake::DoesNotAddUp),
        Finding::NotFound(_)
        | Finding::Conflicting(_)
        | Finding::BalanceDateOutsidePeriod
        | Finding::PostingDateMissing { .. }
        | Finding::DirectionUnproven { .. } => return None,
    };
    Some(Misreading { misread, mistake })
}

fn place_of_row(row: usize, proposals: &ProposedPages) -> Option<Misread> {
    let mut transactions = proposals.iter().flat_map(|(page, proposals)| {
        (1..=proposals.len()).map(|position| Misread::Transaction {
            page: *page,
            position,
        })
    });
    transactions.nth(row.checked_sub(1)?)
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

fn mistake_in(proposal: &ProposedTransaction, page: &PrintedPage) -> Option<Mistake> {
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
    let is_description_near = places(&proposal.description)
        .into_iter()
        .any(|place| beside.iter().any(|other| place.is_beside(*other)));
    if !is_description_near {
        return Some(Mistake::DescriptionNotPrinted);
    }
    if !is_category_printed(proposal, page, &lines) {
        return Some(Mistake::CategoryNotPrinted);
    }
    mistake_in_foreign_details(proposal, page, &lines)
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
    if is_the_charge || !are_all_printed {
        return Some(Mistake::ForeignDetailsNotPrinted);
    }
    let is_rate_left_out = exchange_rate.is_none() && prints_another_rate(proposal, page, lines);
    is_rate_left_out.then_some(Mistake::ExchangeRateLeftOut)
}

fn prints_another_rate(
    proposal: &ProposedTransaction,
    page: &PrintedPage,
    lines: &RangeInclusive<usize>,
) -> bool {
    let named: Vec<&str> = [
        &proposal.transaction_date,
        &proposal.posting_date,
        &proposal.foreign.amount,
        &proposal.foreign.currency,
    ]
    .into_iter()
    .flatten()
    .chain([&proposal.description, &proposal.amount])
    .map(String::as_str)
    .collect();
    let has_a_digit = |word: &str| word.contains(|letter: char| letter.is_ascii_digit());
    page.lines_with_other_words(&named, lines, has_a_digit)
        .into_iter()
        .filter_map(|line| page.lines.get(line.checked_sub(1)?))
        .any(|line| names_an_exchange_rate(line))
}

fn names_an_exchange_rate(line: &str) -> bool {
    let line = line.to_lowercase();
    NAMES_OF_AN_EXCHANGE_RATE
        .iter()
        .any(|name| line.contains(name))
}
