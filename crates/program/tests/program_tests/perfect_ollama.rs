use serde_json::{Value, json};
use statementproof_application::Direction;
use statementproof_model_measurement::{KnownTransaction, Line, MADE_UP_STATEMENTS};

use crate::fake_server::{FakeServer, Reply};
use crate::ollama_server::{ollama_server, transactions};

pub(crate) fn perfect_ollama() -> FakeServer {
    ollama_server(answer)
}

fn answer(page: &str) -> Reply {
    let known = page.lines().filter_map(|line| {
        let (number, text) = line.split_once("| ").unwrap();
        let known = known_transactions().find(|known| printed(known) == text)?;
        Some(transaction(number.parse().unwrap(), known))
    });
    transactions(&known.collect::<Vec<_>>())
}

fn known_transactions() -> impl Iterator<Item = &'static KnownTransaction> {
    let pages = MADE_UP_STATEMENTS
        .iter()
        .flat_map(|statement| statement.pages);
    pages
        .flat_map(|lines| lines.iter())
        .filter_map(|line| match line {
            Line::Entry(known) => Some(known),
            Line::Text(_) => None,
        })
}

fn printed(known: &KnownTransaction) -> String {
    [known.dates, &[known.description, known.amount]]
        .concat()
        .join("  ")
}

fn transaction(line: usize, known: &KnownTransaction) -> Value {
    json!({
        "first_line": line,
        "last_line": line,
        "transaction_date": known.dates.first(),
        "posting_date": known.dates.get(1),
        "description": known.description,
        "amount": known.amount,
        "direction": match known.direction {
            Direction::IncreasesDebt => "increases_debt",
            Direction::ReducesDebt => "reduces_debt",
        },
    })
}
