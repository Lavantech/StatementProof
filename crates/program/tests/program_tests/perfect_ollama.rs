use serde_json::{Value, json};
use statementproof_application::Direction;
use statementproof_model_measurement::{Contents, KnownTransaction, Line, MADE_UP_STATEMENTS};

use crate::fake_server::{FakeServer, Reply, Request};

pub(crate) fn perfect_ollama() -> FakeServer {
    FakeServer::start(|request| match request.path.as_str() {
        "/api/show" => Reply::ok(&json!({})),
        _ => Reply::ok(&json!({
            "message": { "role": "assistant", "content": answer(request).to_string() },
            "done_reason": "stop",
        })),
    })
}

fn answer(request: &Request) -> Value {
    let text = request.body["messages"][1]["content"].as_str().unwrap();
    let lines: Vec<(usize, &str)> = text
        .lines()
        .map(|line| {
            let (number, text) = line.split_once("| ").unwrap();
            (number.parse().unwrap(), text)
        })
        .collect();
    if request.body["format"]["properties"]["transactions"].is_object() {
        let transactions = lines.iter().filter_map(|(number, text)| {
            let known = known_transactions().find(|known| printed(known) == *text)?;
            Some(transaction(*number, known))
        });
        json!({ "transactions": transactions.collect::<Vec<_>>() })
    } else {
        columns(&lines)
    }
}

fn known_transactions() -> impl Iterator<Item = &'static KnownTransaction> {
    let pages = MADE_UP_STATEMENTS
        .iter()
        .filter_map(|statement| match statement.contents {
            Contents::Pdf(pages) => Some(pages),
            Contents::Csv { .. } => None,
        });
    pages
        .flatten()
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

fn columns(lines: &[(usize, &str)]) -> Value {
    let known = MADE_UP_STATEMENTS
        .iter()
        .find_map(|statement| match statement.contents {
            Contents::Csv { columns, .. } if columns[0].0 == lines[0].1 => Some(columns),
            _ => None,
        })
        .unwrap();
    let mut answer = json!({
        "transaction_date": null, "posting_date": null, "description": null, "type": null,
        "amount": null, "debit": null, "credit": null, "currency": null,
    });
    for ((_, field), (number, _)) in known.iter().zip(lines) {
        if let Some(field) = field {
            answer[field.code()] = json!(number);
        }
    }
    answer
}
