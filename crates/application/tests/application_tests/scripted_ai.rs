use std::cell::RefCell;
use std::collections::VecDeque;

use statementproof_application::{
    AiProblem, AiReaders, AssessmentRules, ColumnMatch, ColumnMatcher, Direction,
    MissingPostingDates, ParsedRow, ParsedStatement, PrintedPage, PrintedText, ProposalReader,
    ProposedTransaction, RowProblem, StatementEvidence, TransactionProposer,
};
use statementproof_domain::{Currency, EntryDates, Money, SourceSign, Transaction};

use crate::agreeing_pair::march;

pub(crate) type Answer = Result<Vec<ProposedTransaction>, AiProblem>;
pub(crate) type MatchAnswer = Result<ColumnMatch, AiProblem>;

pub(crate) const WITHOUT_AI: AssessmentRules<'static> = AssessmentRules {
    missing_posting_dates: MissingPostingDates::BlockExport,
    proposals: &CentsReader,
    ai: None,
};

const DAY_BEFORE: &str = "4";

pub(crate) struct CentsReader;

pub(crate) struct ScriptedAi {
    answers: RefCell<VecDeque<Answer>>,
    asked: RefCell<Vec<usize>>,
    matches: RefCell<VecDeque<MatchAnswer>>,
    asked_names: RefCell<Vec<Vec<String>>>,
}

impl ScriptedAi {
    pub(crate) fn answering(answers: impl IntoIterator<Item = Answer>) -> Self {
        Self {
            answers: RefCell::new(answers.into_iter().collect()),
            asked: RefCell::default(),
            matches: RefCell::default(),
            asked_names: RefCell::default(),
        }
    }

    pub(crate) fn matching(matches: impl IntoIterator<Item = MatchAnswer>) -> Self {
        Self {
            matches: RefCell::new(matches.into_iter().collect()),
            ..Self::answering([])
        }
    }

    pub(crate) fn asked_names(&self) -> Vec<Vec<String>> {
        self.asked_names.borrow().clone()
    }

    pub(crate) fn asked(&self) -> Vec<usize> {
        self.asked.borrow().clone()
    }

    pub(crate) fn rules(&self) -> AssessmentRules<'_> {
        AssessmentRules {
            ai: Some(AiReaders {
                pages: self,
                columns: self,
            }),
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

impl ColumnMatcher for ScriptedAi {
    fn match_columns(&self, names: &[String]) -> MatchAnswer {
        self.asked_names.borrow_mut().push(names.to_vec());
        self.matches.borrow_mut().pop_front().unwrap()
    }
}

impl ProposalReader for CentsReader {
    fn read_proposals(
        &self,
        _: &StatementEvidence,
        currency: Currency,
        proposals: &[ProposedTransaction],
    ) -> ParsedStatement {
        let rows = (1..).zip(proposals).map(|(line, proposal)| ParsedRow {
            line,
            outcome: read_cents(proposal, currency),
        });
        ParsedStatement {
            header_line: None,
            unused_columns: Vec::new(),
            rows: rows.collect(),
        }
    }
}

pub(crate) fn printed_pages(pages: &[&str]) -> PrintedText {
    let pages = (1..).zip(pages).map(|(number, text)| PrintedPage {
        number,
        lines: text.lines().map(str::to_owned).collect(),
    });
    PrintedText {
        pages: pages.collect(),
        date_orders: Vec::new(),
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
    let cents = proposal.amount.parse();
    Ok(Transaction::new(
        None,
        dates,
        proposal.description.clone(),
        None,
        Money::from_cents(cents.map_err(|_| RowProblem::InvalidAmount)?, currency),
        match proposal.direction {
            Direction::IncreasesDebt => SourceSign::PurchasesPositive,
            Direction::ReducesDebt => SourceSign::PurchasesNegative,
        },
    )
    .unwrap())
}
