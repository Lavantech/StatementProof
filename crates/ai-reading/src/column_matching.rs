use std::sync::Arc;

use serde_json::{Map, Value, json};
use statementproof_application::{AiProblem, ColumnMatch, ColumnMatcher, StatementField};

use crate::{LanguageModel, Question};

const INSTRUCTIONS: &str = include_str!("column_matching_instructions.txt");
const FIELDS: [StatementField; 8] = [
    StatementField::TransactionDate,
    StatementField::PostingDate,
    StatementField::Description,
    StatementField::Type,
    StatementField::Amount,
    StatementField::Debit,
    StatementField::Credit,
    StatementField::Currency,
];

pub struct ColumnNameReader {
    model: Arc<dyn LanguageModel>,
}

impl ColumnNameReader {
    #[must_use]
    pub fn new(model: Arc<dyn LanguageModel>) -> Self {
        Self { model }
    }
}

impl ColumnMatcher for ColumnNameReader {
    fn match_columns(&self, names: &[String]) -> Result<ColumnMatch, AiProblem> {
        let lines: Vec<String> = (1..)
            .zip(names)
            .map(|(number, name): (usize, _)| format!("{number}| {name}"))
            .collect();
        let answer = self.model.answer(&Question {
            name: "columns_of_a_csv_statement",
            instructions: INSTRUCTIONS,
            text: &lines.join("\n"),
            answer_schema: &answer_schema(),
        })?;
        read_answer(&answer, names.len()).ok_or(AiProblem::AnswerUnusable)
    }
}

fn read_answer(answer: &str, columns: usize) -> Option<ColumnMatch> {
    let answer: Map<String, Value> = serde_json::from_str(answer).ok()?;
    if answer.len() != FIELDS.len() {
        return None;
    }
    let mut matched = vec![None; columns];
    for field in FIELDS {
        let column = answer.get(field.code())?;
        if column.is_null() {
            continue;
        }
        let position = usize::try_from(column.as_u64()?).ok()?.checked_sub(1)?;
        let place = matched.get_mut(position)?;
        if place.replace(field).is_some() {
            return None;
        }
    }
    Some(matched)
}

fn answer_schema() -> Value {
    let properties: Map<String, Value> = FIELDS
        .iter()
        .map(|field| {
            let column = json!({ "type": ["integer", "null"] });
            (field.code().to_owned(), column)
        })
        .collect();
    json!({
        "type": "object",
        "properties": properties,
        "required": FIELDS.map(StatementField::code),
        "additionalProperties": false,
    })
}
