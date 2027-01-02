use statementproof_application::{
    BETWEEN_COLUMNS, PrintedPage, ProposalReader, ProposedPages, ProposedRow, ProposedTransaction,
    RowProblem, StatementEvidence,
};
use statementproof_domain::{
    Currency, Date, DateOrder, EntryDates, Money, StatementPeriod, Transaction, TransactionKind,
};

use crate::PdfStatementReader;
use crate::entries::date_near;
use crate::layout::{Line, Page};
use crate::printed_amount::read_amount;
use crate::printed_date::{PrintedDate, read_date};
use crate::printed_kind::printed_kind;

const UNTIL_THE_CURRENCY_IS_KNOWN: Currency = Currency::Cad;

type Outcome = Result<Transaction, RowProblem>;

struct PrintedBeside<'a> {
    bank_id: Option<&'a str>,
    kind: Option<TransactionKind>,
}

pub(crate) fn pages_with_amounts(pages: &[Page]) -> Vec<PrintedPage> {
    pages
        .iter()
        .filter(|page| page.lines.iter().any(has_an_amount))
        .map(|page| PrintedPage {
            number: page.number,
            lines: page.lines.iter().map(text_of).collect(),
        })
        .collect()
}

fn has_an_amount(line: &Line) -> bool {
    line.words()
        .into_iter()
        .any(|word| read_amount(word).is_some())
}

fn text_of(line: &Line) -> String {
    let segments: Vec<&str> = line
        .segments
        .iter()
        .map(|segment| segment.text.as_str())
        .collect();
    segments.join(BETWEEN_COLUMNS)
}

impl ProposalReader for PdfStatementReader {
    fn read_proposals(
        &self,
        evidence: &StatementEvidence,
        proposals: &ProposedPages,
    ) -> Vec<ProposedRow> {
        let period = evidence.period.found().copied();
        let currency = evidence.currency.found().copied();
        let read_all = |order: &DateOrder| -> Vec<Outcome> {
            let mut outcomes = Vec::new();
            for (number, proposals) in proposals {
                let mut pages = evidence.text.pages.iter();
                let page = pages.find(|page| page.number == *number);
                outcomes.extend(proposals.iter().map(|proposal| {
                    let lines = proposal.first_line..=proposal.last_line;
                    let printed = PrintedBeside {
                        bank_id: evidence.text.transaction_id(*number, &lines),
                        kind: page.and_then(|page| printed_kind(page, &lines, proposal.kind)),
                    };
                    read_proposal(proposal, &printed, currency, period, *order)
                }));
            }
            outcomes
        };
        let outcomes = evidence
            .text
            .date_orders
            .iter()
            .map(read_all)
            .reduce(prefer_readable)
            .unwrap_or_default();
        (1..)
            .zip(outcomes)
            .map(|(number, outcome)| ProposedRow { number, outcome })
            .collect()
    }
}

fn prefer_readable(first: Vec<Outcome>, second: Vec<Outcome>) -> Vec<Outcome> {
    let readable = |rows: &[Outcome]| rows.iter().filter(|row| row.is_ok()).count();
    match readable(&first).cmp(&readable(&second)) {
        std::cmp::Ordering::Greater => first,
        std::cmp::Ordering::Less => second,
        std::cmp::Ordering::Equal => first
            .into_iter()
            .zip(second)
            .map(|(first, second)| {
                if first == second {
                    first
                } else {
                    Err(RowProblem::InvalidTransactionDate)
                }
            })
            .collect(),
    }
}

fn read_proposal(
    proposal: &ProposedTransaction,
    printed: &PrintedBeside<'_>,
    currency: Option<Currency>,
    period: Option<StatementPeriod>,
    order: DateOrder,
) -> Outcome {
    let read = |printed: &Option<String>, problem| {
        printed
            .as_deref()
            .map(|text| read_whole_date(text, period, order).ok_or(problem))
            .transpose()
    };
    let transacted = read(
        &proposal.transaction_date,
        RowProblem::InvalidTransactionDate,
    )?;
    let posted = read(&proposal.posting_date, RowProblem::InvalidPostingDate)?;
    if let (Some(posted), Some(period)) = (posted, period)
        && !period.contains(posted)
    {
        return Err(RowProblem::InvalidPostingDate);
    }
    let dates = match (transacted, posted) {
        (Some(transacted), Some(posted)) if posted < transacted => {
            return Err(RowProblem::PostedBeforeTransacted);
        }
        (Some(transacted), Some(posted)) => EntryDates::Both { transacted, posted },
        (Some(transacted), None) => EntryDates::Transacted(transacted),
        (None, Some(posted)) => EntryDates::Posted(posted),
        (None, None) => return Err(RowProblem::InvalidTransactionDate),
    };
    let cents = customer_cents(&proposal.amount, proposal.kind)?;
    let foreign = proposal
        .foreign
        .read()
        .filter(|foreign| {
            currency.is_none_or(|own| foreign.currency.as_deref() != Some(own.code()))
        })
        .ok_or(RowProblem::InvalidForeignDetails)?;
    Ok(Transaction {
        bank_id: printed.bank_id.map(str::to_owned),
        dates,
        kind: printed.kind.unwrap_or(proposal.kind),
        description: proposal.description.clone(),
        category: proposal.category.clone(),
        amount: Money::from_cents(cents, currency.unwrap_or(UNTIL_THE_CURRENCY_IS_KNOWN)),
        foreign,
    })
}

fn customer_cents(printed: &str, kind: TransactionKind) -> Result<i64, RowProblem> {
    let cents = read_amount(printed).ok_or(RowProblem::InvalidAmount)?;
    if !kind.increases_debt() {
        return cents.checked_abs().ok_or(RowProblem::InvalidAmount);
    }
    if cents < 0 {
        return Err(RowProblem::SignContradictsDirection);
    }
    cents.checked_neg().ok_or(RowProblem::InvalidAmount)
}

fn read_whole_date(text: &str, period: Option<StatementPeriod>, order: DateOrder) -> Option<Date> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (date, []) = read_date(&words, order)? else {
        return None;
    };
    match (date, period) {
        (date, Some(period)) => date_near(date, period),
        (PrintedDate::Full(date), None) => Some(date),
        (PrintedDate::MonthAndDay { .. }, None) => None,
    }
}
