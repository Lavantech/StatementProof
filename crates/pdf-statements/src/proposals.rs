use statementproof_application::{
    DateOrder, Direction, ParsedRow, ParsedStatement, PrintedPage, ProposalReader,
    ProposedTransaction, RowProblem, StatementEvidence,
};
use statementproof_domain::{
    Currency, Date, EntryDates, Money, SourceSign, StatementPeriod, Transaction,
};

use crate::PdfStatementReader;
use crate::entries::date_near;
use crate::layout::{Line, Page};
use crate::printed_amount::read_amount;
use crate::printed_date::{PrintedDate, read_date};

const BETWEEN_COLUMNS: &str = "  ";

type Row = Result<Transaction, RowProblem>;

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
        currency: Currency,
        proposals: &[ProposedTransaction],
    ) -> ParsedStatement {
        let period = evidence.period.found().copied();
        let read_all = |order: &DateOrder| -> Vec<Row> {
            proposals
                .iter()
                .map(|proposal| read_proposal(proposal, currency, period, *order))
                .collect()
        };
        let rows = evidence
            .text
            .date_orders
            .iter()
            .map(read_all)
            .reduce(prefer_readable)
            .unwrap_or_default();
        ParsedStatement {
            header_line: None,
            unused_columns: Vec::new(),
            rows: (1..)
                .zip(rows)
                .map(|(line, outcome)| ParsedRow { line, outcome })
                .collect(),
        }
    }
}

fn prefer_readable(first: Vec<Row>, second: Vec<Row>) -> Vec<Row> {
    let readable = |rows: &[Row]| rows.iter().filter(|row| row.is_ok()).count();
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
    currency: Currency,
    period: Option<StatementPeriod>,
    order: DateOrder,
) -> Row {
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
    let cents = read_amount(&proposal.amount).ok_or(RowProblem::InvalidAmount)?;
    let source_sign = match (proposal.direction, cents.is_negative()) {
        (Direction::IncreasesDebt, true) => return Err(RowProblem::SignContradictsDirection),
        (Direction::IncreasesDebt, false) | (Direction::ReducesDebt, true) => {
            SourceSign::PurchasesPositive
        }
        (Direction::ReducesDebt, false) => SourceSign::PurchasesNegative,
    };
    Transaction::new(
        None,
        dates,
        proposal.description.clone(),
        None,
        Money::from_cents(cents, currency),
        source_sign,
    )
    .map_err(|_| RowProblem::InvalidAmount)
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
