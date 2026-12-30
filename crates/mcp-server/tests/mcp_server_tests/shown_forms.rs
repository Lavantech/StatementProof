use std::fs;

use rmcp::model::ElicitResult;
use rmcp::service::ClientLifecycleMode;
use serde_json::{Value, json};

use crate::assistant::{Assistant, Owner, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::file_names::file_names;
use crate::synthetic_statement::text_of;
use statementproof_pdf_drawing::draw_pages;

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

pub(crate) fn with_january(text: &str) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.pdf", draw_pages(&[text]));
    files
}

pub(crate) fn without_facts(month: usize) -> String {
    let text = text_of(month);
    let (_, below_the_facts) = text.split_once("$10.00\n").unwrap();
    format!("Minimum payment\n$10.00\n{below_the_facts}")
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

pub(crate) async fn read_and_export(
    files: &BankFiles,
    answer: impl Fn(usize, &Value) -> ElicitResult + Send + Sync + 'static,
) -> (Value, Vec<Value>) {
    let ollama = FakeOllama::start(Mood::Right);
    export_with(files, &ollama.settings(), answer).await
}
