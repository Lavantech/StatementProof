use statementproof_application::{
    AssessmentRules, MissingPostingDates, PrintedPage, PrintedText, ProposalReader, ProposedPages,
    ProposedRow, ProposedTransaction, RowProblem, StatementEvidence,
};
use statementproof_domain::{
    Currency, EntryDates, ForeignDetails, Money, Transaction, TransactionKind,
};

use crate::agreeing_statement::march;

pub(crate) const RULES: AssessmentRules<'static> = AssessmentRules {
    missing_posting_dates: MissingPostingDates::BlockExport,
    proposals: &CentsReader,
};
pub(crate) const PAID: &str = "paid";

const DAY_BEFORE: &str = "4";

pub(crate) struct CentsReader;

pub(crate) fn read_carefully(page: &PrintedPage) -> Vec<ProposedTransaction> {
    let lines = page.lines.iter().zip(1..).filter_map(|(text, line)| {
        let mut words: Vec<&str> = text.split_whitespace().collect();
        let is_payment = words.pop_if(|word| *word == PAID).is_some();
        let [_, day, description @ .., amount] = words.as_slice() else {
            return None;
        };
        let mut transaction = proposed(line, [day, &description.join(" "), amount]);
        if is_payment {
            transaction.kind = TransactionKind::Payment;
        }
        Some(transaction)
    });
    lines.collect()
}

impl ProposalReader for CentsReader {
    fn read_proposals(
        &self,
        evidence: &StatementEvidence,
        proposals: &ProposedPages,
    ) -> Vec<ProposedRow> {
        let currency = evidence.currency.found().copied().unwrap_or(Currency::Cad);
        let proposals = proposals.values().flatten();
        let rows = (1..).zip(proposals).map(|(number, proposal)| ProposedRow {
            number,
            outcome: read_cents(proposal, currency),
        });
        rows.collect()
    }
}

pub(crate) fn printed_pages(pages: &[&str]) -> PrintedText {
    let pages = (1..).zip(pages).map(|(number, text)| PrintedPage {
        number,
        lines: text.lines().map(str::to_owned).collect(),
    });
    PrintedText {
        pages: pages.collect(),
        ..PrintedText::default()
    }
}

pub(crate) fn proposed(line: usize, printed: [&str; 3]) -> ProposedTransaction {
    let [day, description, amount] = printed;
    ProposedTransaction {
        category: None,
        first_line: line,
        last_line: line,
        transaction_date: Some(DAY_BEFORE.to_owned()),
        posting_date: Some(day.to_owned()),
        description: description.to_owned(),
        amount: amount.to_owned(),
        kind: TransactionKind::Purchase,
        foreign: ForeignDetails::default(),
    }
}

fn read_cents(
    proposal: &ProposedTransaction,
    currency: Currency,
) -> Result<Transaction, RowProblem> {
    let day = |text: &Option<String>| Some(march(text.as_ref()?.parse().unwrap()));
    let dates = match (day(&proposal.transaction_date), day(&proposal.posting_date)) {
        (Some(transacted), Some(posted)) => EntryDates::Both { transacted, posted },
        (Some(transacted), None) => EntryDates::Transacted(transacted),
        (None, posted) => EntryDates::Posted(posted.unwrap()),
    };
    let cents: Result<i64, _> = proposal.amount.parse();
    let cents = cents.map_err(|_| RowProblem::InvalidAmount)?;
    let bank_id = proposal.description.split_once('#').map(|(_, id)| id);
    Ok(Transaction {
        kind: proposal.kind,
        category: proposal.category.clone(),
        bank_id: bank_id.map(str::to_owned),
        dates,
        description: proposal.description.clone(),
        amount: Money::from_cents(
            if proposal.kind.increases_debt() {
                -cents
            } else {
                cents
            },
            currency,
        ),
        foreign: ForeignDetails::default(),
    })
}
