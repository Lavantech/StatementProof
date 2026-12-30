use std::fs;

use rmcp::model::ElicitResult;
use rmcp::service::ClientLifecycleMode;
use serde_json::{Value, json};

use crate::assistant::{Assistant, Owner, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::file_names::file_names;

pub(crate) const STATEMENT: &str = "\
Statement period: Jan 1, 2020 – Jan 28, 2020
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$80.00|$699.75|$10.00
Trans date|Post date|Description|Amount (CAD)
Jan 3|Jan 4|SYNTHETIC CAFE|$4.25
Jan 15|Jan 16|SYNTHETIC SHOP|$615.50";

pub(crate) fn january() -> Value {
    json!({
        "account": "1234",
        "first_day": "2020-01-01",
        "last_day": "2020-01-28",
        "opening_balance": "80.00",
        "closing_balance": "699.75",
    })
}

pub(crate) fn with(answers: &Value, more: Value) -> Value {
    let mut answers = answers.clone();
    let more = more.as_object().unwrap().clone();
    answers.as_object_mut().unwrap().extend(more);
    answers
}

pub(crate) fn exported(transactions: usize) -> Value {
    json!([{
        "first_day": "2020-01-01",
        "last_day": "2020-01-28",
        "format": "ofx",
        "transactions": transactions,
        "problem": null
    }])
}

pub(crate) fn names(form: &Value) -> Vec<&str> {
    let order = form["order"].as_array().unwrap();
    order.iter().map(|name| name.as_str().unwrap()).collect()
}

pub(crate) fn message(form: &Value) -> &str {
    form["message"].as_str().unwrap()
}

pub(crate) fn with_csv(csv: &str) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.csv", csv);
    files
}

pub(crate) fn ofx_in(files: &BankFiles) -> String {
    let outbox = files.folder("home", "outbox");
    let names = file_names(&outbox);
    assert_eq!(names.len(), 1);
    fs::read_to_string(outbox.join(&names[0])).unwrap()
}

pub(crate) async fn export(
    files: &BankFiles,
    settings: &str,
    way: ClientLifecycleMode,
    answer: impl Fn(usize, &Value) -> ElicitResult + Send + Sync + 'static,
) -> (Value, Vec<Value>) {
    let configuration = files.settings("home", settings);
    let owner = Owner::answering(answer);
    let assistant = Assistant::connect_for(owner, &configuration, way).await;
    let result = assistant.ask("export_statements", json!({})).await;
    (result, assistant.forms())
}

pub(crate) async fn export_with(
    files: &BankFiles,
    settings: &str,
    answer: impl Fn(usize, &Value) -> ElicitResult + Send + Sync + 'static,
) -> (Value, Vec<Value>) {
    let [way, _] = ways_to_ask();
    export(files, settings, way, answer).await
}

pub(crate) fn suggested(form: &Value) -> Vec<&str> {
    let questions = &form["requestedSchema"]["properties"];
    let suggested = names(form)
        .into_iter()
        .map(|name| questions[name]["default"].as_str().unwrap_or_default());
    suggested.collect()
}
