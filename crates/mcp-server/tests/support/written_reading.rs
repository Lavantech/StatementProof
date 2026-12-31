use serde_json::{Value, json};
use statementproof_application::{Direction, ProposedTransaction};

pub(crate) fn written_reading(
    pages: &Value,
    read: impl Fn(&[String]) -> Vec<ProposedTransaction>,
) -> Value {
    let pages = pages.as_array().unwrap().iter();
    let readings = pages.map(|page| {
        let lines: Vec<String> = serde_json::from_value(page["lines"].clone()).unwrap();
        let transactions: Vec<Value> = read(&lines).iter().map(written).collect();
        json!({ "page": page["page"], "transactions": transactions })
    });
    json!({ "readings": readings.collect::<Vec<_>>() })
}

fn written(transaction: &ProposedTransaction) -> Value {
    json!({
        "first_line": transaction.first_line,
        "last_line": transaction.last_line,
        "transaction_date": transaction.transaction_date,
        "posting_date": transaction.posting_date,
        "description": transaction.description,
        "amount": transaction.amount,
        "foreign_amount": transaction.foreign.amount,
        "foreign_currency": transaction.foreign.currency,
        "exchange_rate": transaction.foreign.exchange_rate,
        "direction": match transaction.direction {
            Direction::IncreasesDebt => "increases_debt",
            Direction::ReducesDebt => "reduces_debt",
        },
    })
}
