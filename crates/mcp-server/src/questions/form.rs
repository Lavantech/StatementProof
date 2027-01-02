use base16ct::lower::encode_string;
use sha2::{Digest, Sha256};
use statementproof_application::Confirmation;
use statementproof_domain::Currency;

use super::question_names::confirmation_question;

const ID_LENGTH: usize = 16;
const CURRENCIES: [Currency; 3] = [Currency::Cad, Currency::Usd, Currency::Aud];

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Form {
    pub(crate) id: String,
    pub(crate) message: String,
    pub(crate) questions: Vec<Question>,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Question {
    pub(crate) name: String,
    pub(crate) label: String,
    pub(crate) hint: String,
    pub(crate) kind: Kind,
    pub(crate) suggested: String,
    pub(crate) is_required: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    Digits,
    Day,
    Text,
    Choice(Vec<Choice>),
    Yes,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) value: String,
    pub(crate) meaning: String,
}

impl Form {
    pub(crate) fn asks_to_compare_a_scan(&self) -> bool {
        let question = confirmation_question(Confirmation::Scan);
        self.questions.iter().any(|asked| asked.name == question)
    }
}

impl Question {
    pub(super) fn new(name: impl Into<String>, label: impl Into<String>, kind: Kind) -> Self {
        Self {
            is_required: kind != Kind::Yes,
            name: name.into(),
            label: label.into(),
            hint: String::new(),
            kind,
            suggested: String::new(),
        }
    }

    pub(super) fn with_hint(self, hint: impl Into<String>) -> Self {
        Self {
            hint: hint.into(),
            ..self
        }
    }

    pub(super) fn with_suggestion(self, suggested: Option<String>) -> Self {
        Self {
            is_required: self.is_required && suggested.is_none(),
            suggested: suggested.unwrap_or_default(),
            ..self
        }
    }
}

impl Choice {
    pub(super) fn new(value: impl Into<String>, meaning: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            meaning: meaning.into(),
        }
    }
}

pub(super) fn form_id_from(parts: &[&[u8]]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
    }
    encode_string(&hash.finalize())
        .chars()
        .take(ID_LENGTH)
        .collect()
}

pub(super) fn currencies() -> Kind {
    Kind::Choice(
        CURRENCIES
            .map(|currency| Choice::new(currency.code(), currency.code()))
            .to_vec(),
    )
}
