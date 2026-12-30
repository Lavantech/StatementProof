use statementproof_domain::Currency;

const LONGEST_TEXT: usize = 120;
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
}

impl Choice {
    pub(super) fn new(value: impl Into<String>, meaning: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            meaning: meaning.into(),
        }
    }
}

pub(super) fn currencies() -> Kind {
    Kind::Choice(
        CURRENCIES
            .map(|currency| Choice::new(currency.code(), currency.code()))
            .to_vec(),
    )
}

pub(super) fn plain(text: &str) -> String {
    let printable: String = text
        .chars()
        .map(|character| if hides(character) { ' ' } else { character })
        .take(LONGEST_TEXT)
        .collect();
    if text.chars().count() > LONGEST_TEXT {
        printable + "…"
    } else {
        printable
    }
}

fn hides(character: char) -> bool {
    character.is_control()
        || matches!(character,
            '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}')
}
