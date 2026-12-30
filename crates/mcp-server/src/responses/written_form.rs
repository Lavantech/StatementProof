use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;

use crate::questions::{Choice, Form, Kind, Question};

#[derive(Serialize, JsonSchema)]
pub(super) struct WrittenForm {
    question_id: String,
    about: String,
    ask_for: Vec<WrittenQuestion>,
}

#[derive(Serialize, JsonSchema)]
struct WrittenQuestion {
    name: String,
    label: String,
    hint: String,
    choices: BTreeMap<String, String>,
    suggested: String,
    is_required: bool,
}

impl From<Form> for WrittenForm {
    fn from(form: Form) -> Self {
        Self {
            question_id: form.id,
            about: form.message,
            ask_for: form
                .questions
                .into_iter()
                .map(WrittenQuestion::from)
                .collect(),
        }
    }
}

impl From<Question> for WrittenQuestion {
    fn from(question: Question) -> Self {
        let choices = match question.kind {
            Kind::Choice(choices) => choices,
            Kind::Yes => vec![Choice {
                value: true.to_string(),
                meaning: question.label.clone(),
            }],
            Kind::Digits | Kind::Day | Kind::Text => Vec::new(),
        };
        Self {
            name: question.name,
            label: question.label,
            hint: question.hint,
            choices: choices
                .into_iter()
                .map(|choice| (choice.value, choice.meaning))
                .collect(),
            suggested: question.suggested,
            is_required: question.is_required,
        }
    }
}
