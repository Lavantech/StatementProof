use std::cell::RefCell;
use std::collections::VecDeque;

use statementproof_application::{
    AiProblem, AssessmentRules, Direction, MissingPostingDates, PrintedPage, PrintedText,
    ProposalReader, ProposedPages, ProposedRow, ProposedTransaction, RowProblem, StatementEvidence,
    TransactionProposer,
};
use statementproof_domain::{Currency, EntryDates, Money, Transaction};

use crate::agreeing_statement::march;

pub(crate) type Answer = Result<Vec<ProposedTransaction>, AiProblem>;

pub(crate) const WITHOUT_AI: AssessmentRules<'static> = AssessmentRules {
    missing_posting_dates: MissingPostingDates::BlockExport,
    proposals: &CentsReader,
    ai: None,
};
pub(crate) const WITH_AI: AssessmentRules<'static> = AssessmentRules {
    ai: Some(&CarefulAi),
    ..WITHOUT_AI
};
pub(crate) const PAID: &str = "paid";

const DAY_BEFORE: &str = "4";

pub(crate) struct CentsReader;

pub(crate) struct CarefulAi;

pub(crate) struct ScriptedAi {
    answers: RefCell<VecDeque<Answer>>,
    asked: RefCell<Vec<usize>>,
}

impl ScriptedAi {
    pub(crate) fn answering(answers: impl IntoIterator<Item = Answer>) -> Self {
        Self {
            answers: RefCell::new(answers.into_iter().collect()),
            asked: RefCell::default(),
        }
    }

    pub(crate) fn asked(&self) -> Vec<usize> {
        self.asked.borrow().clone()
    }

    pub(crate) fn rules(&self) -> AssessmentRules<'_> {
        AssessmentRules {
            ai: Some(self),
            ..WITHOUT_AI
        }
    }
}

impl TransactionProposer for ScriptedAi {
    fn propose(&self, page: &PrintedPage) -> Answer {
        self.asked.borrow_mut().push(page.number);
        self.answers.borrow_mut().pop_front().unwrap()
    }
}

impl TransactionProposer for CarefulAi {
    fn propose(&self, page: &PrintedPage) -> Answer {
        let lines = page.lines.iter().zip(1..).filter_map(|(text, line)| {
            let mut words: Vec<&str> = text.split_whitespace().collect();
            let is_payment = words.pop_if(|word| *word == PAID).is_some();
            let [_, day, description @ .., amount] = words.as_slice() else {
                return None;
            };
            let mut transaction = proposed(line, [day, &description.join(" "), amount]);
            if is_payment {
                transaction.direction = Direction::ReducesDebt;
            }
            Some(transaction)
        });
        Ok(lines.collect())
    }
}

impl ProposalReader for CentsReader {
    fn read_proposals(
        &self,
        _: &StatementEvidence,
        currency: Currency,
        proposals: &ProposedPages,
    ) -> Vec<ProposedRow> {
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
        first_line: line,
        last_line: line,
        transaction_date: Some(DAY_BEFORE.to_owned()),
        posting_date: Some(day.to_owned()),
        description: description.to_owned(),
        amount: amount.to_owned(),
        direction: Direction::IncreasesDebt,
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
        bank_id: bank_id.map(str::to_owned),
        dates,
        description: proposal.description.clone(),
        amount: Money::from_cents(
            match proposal.direction {
                Direction::IncreasesDebt => -cents,
                Direction::ReducesDebt => cents,
            },
            currency,
        ),
    })
}
