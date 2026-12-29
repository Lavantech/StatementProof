use maud::{Html, html};
use statementproof_application::{ConfirmedStatement, Evidence, StatementEvidence};
use statementproof_domain::{AmountOwed, Currency};

use super::wording::amount;
use crate::decision_form::DecisionForm;

const CURRENCIES: [Currency; 3] = [Currency::Cad, Currency::Usd, Currency::Aud];

pub(super) struct Question<'a> {
    pub(super) name: &'static str,
    pub(super) label: &'static str,
    pub(super) hint: &'static str,
    pub(super) kind: Kind,
    pub(super) typed: &'a str,
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Digits,
    Day,
    Balance,
    Text,
    Choice(&'static [(&'static str, &'static str)]),
    Currency,
}

pub(super) struct Fact<'a> {
    label: &'static str,
    state: State,
    questions: Vec<Question<'a>>,
}

enum State {
    Known(String),
    NotFound,
    Conflicting(Vec<String>),
}

impl State {
    fn of<T>(evidence: &Evidence<T>, show: impl Fn(&T) -> String) -> Self {
        match evidence {
            Evidence::Found { value, page } => Self::Known(on_page(&show(value), *page)),
            Evidence::Confirmed { value } => {
                Self::Known(format!("{}, confirmed by you", show(value)))
            }
            Evidence::NotFound => Self::NotFound,
            Evidence::Conflicting { candidates } => Self::Conflicting(
                candidates
                    .iter()
                    .map(|candidate| on_page(&show(&candidate.value), candidate.page))
                    .collect(),
            ),
        }
    }

    fn is_known(&self) -> bool {
        matches!(self, Self::Known(_))
    }
}

impl Fact<'_> {
    pub(super) fn is_open(&self) -> bool {
        !self.state.is_known()
    }

    pub(super) fn show(&self, asks: bool) -> Html {
        html! {
            tr {
                th scope="row" { (self.label) }
                td {
                    @match &self.state {
                        State::Known(value) => (value),
                        State::NotFound => span.open { "Not found" },
                        State::Conflicting(values) => {
                            span.open { "Several values" }
                            ul { @for value in values { li { (value) } } }
                        }
                    }
                    @if asks && self.is_open() {
                        @for question in &self.questions { (question.show()) }
                    }
                }
            }
        }
    }
}

impl Question<'_> {
    pub(super) fn show(&self) -> Html {
        html! {
            label {
                (self.label)
                @match self.kind {
                    Kind::Digits => input name=(self.name) value=(self.typed) inputmode="numeric"
                        maxlength="4" autocomplete="off";,
                    Kind::Day => input type="date" name=(self.name) value=(self.typed);,
                    Kind::Balance => input name=(self.name) value=(self.typed)
                        inputmode="decimal" autocomplete="off";,
                    Kind::Text => input name=(self.name) value=(self.typed) autocomplete="off";,
                    Kind::Choice(choices) => (choice(self.name, self.typed, choices.iter().copied())),
                    Kind::Currency => (choice(
                        self.name,
                        self.typed,
                        CURRENCIES.map(|currency| (currency.code(), currency.code())).into_iter(),
                    )),
                }
                @if !self.hint.is_empty() { small { (self.hint) } }
            }
        }
    }
}

pub(super) fn statement_facts<'a>(
    evidence: &StatementEvidence,
    confirmed: &ConfirmedStatement,
    typed: &'a DecisionForm,
) -> Vec<Fact<'a>> {
    let evidence = confirmed.fill_gaps(evidence);
    let balance = |owed: &AmountOwed| amount(owed.cents());
    vec![
        Fact {
            label: "Account",
            state: State::of(&evidence.account, |account| {
                format!("•••• {}", account.last_digits())
            }),
            questions: vec![Question {
                name: "account",
                label: "Last four digits",
                hint: "",
                kind: Kind::Digits,
                typed: &typed.account,
            }],
        },
        Fact {
            label: "Statement period",
            state: State::of(&evidence.period, |period| {
                format!("{} to {}", period.first(), period.last())
            }),
            questions: vec![
                Question {
                    name: "first_day",
                    label: "First day",
                    hint: "",
                    kind: Kind::Day,
                    typed: &typed.first_day,
                },
                Question {
                    name: "last_day",
                    label: "Last day",
                    hint: "",
                    kind: Kind::Day,
                    typed: &typed.last_day,
                },
            ],
        },
        Fact {
            label: "Opening balance",
            state: State::of(&evidence.opening_balance, balance),
            questions: vec![Question {
                name: "opening_balance",
                label: "What you owed at the start",
                hint: "Use a minus sign if the bank owed you.",
                kind: Kind::Balance,
                typed: &typed.opening_balance,
            }],
        },
        Fact {
            label: "Closing balance",
            state: State::of(&evidence.closing_balance, balance),
            questions: vec![Question {
                name: "closing_balance",
                label: "What you owed at the end",
                hint: "Use a minus sign if the bank owed you.",
                kind: Kind::Balance,
                typed: &typed.closing_balance,
            }],
        },
        Fact {
            label: "Balance date",
            state: State::of(&evidence.balance_date, ToString::to_string),
            questions: vec![Question {
                name: "balance_date",
                label: "Date of the closing balance",
                hint: "If you leave it empty, the last day you typed above is used.",
                kind: Kind::Day,
                typed: &typed.balance_date,
            }],
        },
        Fact {
            label: "Currency",
            state: State::of(&evidence.currency, |currency| currency.code().to_owned()),
            questions: vec![Question {
                name: "currency",
                label: "Currency",
                hint: "If no page names it, the currency of the CSV is used.",
                kind: Kind::Currency,
                typed: &typed.currency,
            }],
        },
    ]
}

fn choice<'a>(name: &str, typed: &str, choices: impl Iterator<Item = (&'a str, &'a str)>) -> Html {
    html! {
        select name=(name) {
            option value="" { "Choose" }
            @for (value, text) in choices {
                option value=(value) selected[value == typed] { (text) }
            }
        }
    }
}

fn on_page(value: &str, page: usize) -> String {
    format!("{value}, on page {page}")
}
