use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use statementproof_application::{
    AiProblem, Direction, PrintedPage, ProposedTransaction, TransactionProposer,
};

use crate::hidden_words::HiddenWords;
use crate::{LanguageModel, Question};

const INSTRUCTIONS: &str = include_str!("page_reading_instructions.txt");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disclosure {
    HiddenWords,
    FullText,
}

pub struct PageReader {
    model: Arc<dyn LanguageModel>,
    disclosure: Disclosure,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    transactions: Vec<AnsweredTransaction>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnsweredTransaction {
    first_line: usize,
    last_line: usize,
    transaction_date: Option<String>,
    posting_date: Option<String>,
    description: String,
    amount: String,
    direction: AnsweredDirection,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum AnsweredDirection {
    IncreasesDebt,
    ReducesDebt,
}

impl PageReader {
    #[must_use]
    pub fn new(model: Arc<dyn LanguageModel>, disclosure: Disclosure) -> Self {
        Self { model, disclosure }
    }
}

impl TransactionProposer for PageReader {
    fn propose(&self, page: &PrintedPage) -> Result<Vec<ProposedTransaction>, AiProblem> {
        let mut hidden = HiddenWords::default();
        let lines: Vec<String> = (1..)
            .zip(&page.lines)
            .map(|(number, line): (usize, _)| match self.disclosure {
                Disclosure::FullText => format!("{number}| {line}"),
                Disclosure::HiddenWords => format!("{number}| {}", hidden.hide(line)),
            })
            .collect();
        let answer = self.model.answer(&Question {
            name: "transactions_of_a_page",
            instructions: INSTRUCTIONS,
            text: &lines.join("\n"),
            answer_schema: &answer_schema(),
        })?;
        let answer: Answer =
            serde_json::from_str(&answer).map_err(|_| AiProblem::AnswerUnusable)?;
        Ok(answer
            .transactions
            .into_iter()
            .map(|transaction| transaction.reveal(&hidden))
            .collect())
    }
}

impl AnsweredTransaction {
    fn reveal(self, hidden: &HiddenWords) -> ProposedTransaction {
        let reveal = |text: String| hidden.reveal(&text);
        ProposedTransaction {
            first_line: self.first_line,
            last_line: self.last_line,
            transaction_date: self.transaction_date.map(reveal),
            posting_date: self.posting_date.map(reveal),
            description: reveal(self.description),
            amount: reveal(self.amount),
            direction: match self.direction {
                AnsweredDirection::IncreasesDebt => Direction::IncreasesDebt,
                AnsweredDirection::ReducesDebt => Direction::ReducesDebt,
            },
        }
    }
}

fn answer_schema() -> Value {
    let text = json!({ "type": "string" });
    let text_or_nothing = json!({ "type": ["string", "null"] });
    let line = json!({ "type": "integer" });
    json!({
        "type": "object",
        "properties": {
            "transactions": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "first_line": line,
                        "last_line": line,
                        "transaction_date": text_or_nothing,
                        "posting_date": text_or_nothing,
                        "description": text,
                        "amount": text,
                        "direction": {
                            "type": "string",
                            "enum": ["increases_debt", "reduces_debt"],
                        },
                    },
                    "required": [
                        "first_line",
                        "last_line",
                        "transaction_date",
                        "posting_date",
                        "description",
                        "amount",
                        "direction",
                    ],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["transactions"],
        "additionalProperties": false,
    })
}
