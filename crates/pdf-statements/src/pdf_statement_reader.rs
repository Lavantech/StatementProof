use std::time::{Duration, Instant};

use statementproof_application::{
    Evidence, EvidenceProblem, EvidenceReader, PrintedText, StatementEvidence,
};
use statementproof_domain::{AmountOwed, Currency, Date, DateOrder, StatementPeriod};

use crate::account::find_account;
use crate::balances::{PrintedBalance, closing_balances, opening_balances};
use crate::currency::currencies_of_amounts;
use crate::entries::find_entries;
use crate::labels::{Reading, settle};
use crate::layout::Page;
use crate::page_text::{PageTexts, read_pages};
use crate::period::find_period;
use crate::proposals::pages_with_amounts;
use crate::text_recognition::TextRecognition;
use crate::transaction_ids::find_transaction_ids;

const MAX_TIME: Duration = Duration::from_secs(10);
const ONLY_ON_CREDIT_CARD_STATEMENTS: &[&str] = &[
    "minimum payment",
    "minimum amount due",
    "credit limit",
    "available credit",
];

pub struct PdfStatementReader;

pub struct StatementReaderWithScans<'a> {
    pub recognition: &'a dyn TextRecognition,
    pub until: Option<Instant>,
}

impl PdfStatementReader {
    pub fn read_evidence_within(
        &self,
        document: &[u8],
        max_time: Duration,
    ) -> Result<StatementEvidence, EvidenceProblem> {
        read_pages(document, max_time, None).and_then(evidence_on)
    }
}

impl EvidenceReader for PdfStatementReader {
    fn read_evidence(&self, document: &[u8]) -> Result<StatementEvidence, EvidenceProblem> {
        self.read_evidence_within(document, MAX_TIME)
    }
}

impl EvidenceReader for StatementReaderWithScans<'_> {
    fn read_evidence(&self, document: &[u8]) -> Result<StatementEvidence, EvidenceProblem> {
        read_pages(document, MAX_TIME, Some(self)).and_then(evidence_on)
    }
}

fn evidence_on(texts: PageTexts) -> Result<StatementEvidence, EvidenceProblem> {
    let PageTexts { pages, is_scanned } = texts;
    if !is_a_credit_card_statement(&pages) {
        return Err(if is_scanned {
            EvidenceProblem::ScanUnclear
        } else {
            EvidenceProblem::NotACreditCardStatement
        });
    }
    let period = find_period(&pages);
    let order = period
        .orders
        .first()
        .copied()
        .unwrap_or(DateOrder::MonthFirst);
    let opening = opening_balances(&pages, order);
    let closing = closing_balances(&pages, order);

    Ok(StatementEvidence {
        account: find_account(&pages),
        opening_balance: owed(&opening),
        closing_balance: owed(&closing),
        balance_date: balance_date(&closing, &period.evidence),
        currency: settle([
            stated_currencies(opening.iter().chain(&closing)),
            currencies_of_amounts(&pages),
        ]),
        entries: find_entries(&pages, period.evidence.found().copied(), &period.orders),
        text: PrintedText {
            pages: pages_with_amounts(&pages),
            date_orders: period.orders,
            transaction_ids: find_transaction_ids(&pages),
        },
        period: period.evidence,
        is_scanned,
    })
}

fn is_a_credit_card_statement(pages: &[Page]) -> bool {
    pages.iter().flat_map(Page::segments).any(|segment| {
        let text = segment.text.to_lowercase();
        ONLY_ON_CREDIT_CARD_STATEMENTS
            .iter()
            .any(|phrase| text.contains(phrase))
    })
}

fn owed(balances: &[Reading<PrintedBalance>]) -> Evidence<AmountOwed> {
    settle([balances
        .iter()
        .map(|(page, balance)| (*page, balance.owed))
        .collect()])
}

fn stated_currencies<'a>(
    balances: impl Iterator<Item = &'a Reading<PrintedBalance>>,
) -> Vec<Reading<Currency>> {
    balances
        .filter_map(|(page, balance)| Some((*page, balance.currency?)))
        .collect()
}

fn balance_date(
    closing: &[Reading<PrintedBalance>],
    period: &Evidence<StatementPeriod>,
) -> Evidence<Date> {
    let last_day = |date| period.found().map_or(date, |period| period.last());
    let printed = closing
        .iter()
        .filter_map(|(page, balance)| {
            let date = balance.date?;
            Some((*page, date.on_or_before(last_day(Date::MAX))?))
        })
        .collect();
    let end_of_period = if let Evidence::Found { value, page } = period {
        vec![(*page, value.last())]
    } else {
        Vec::new()
    };
    settle([printed, end_of_period])
}
