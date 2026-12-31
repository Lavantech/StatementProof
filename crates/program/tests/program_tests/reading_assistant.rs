use serde_json::{Map, Value, json};
use statementproof_application::ProposedTransaction;

use crate::assistant::{Assistant, ask, ask_with};
use crate::printed_rows::read_rows;
use crate::written_reading::written_reading;

const MOST_PAGES: usize = 1_000;

pub(crate) async fn agree(assistant: &Assistant, tool: &'static str, folder: Option<&str>) {
    let request = json!({ "folder": folder, "user_agreed": true });
    let request = request.as_object().unwrap();
    for permission in ["ask_the_user", "given"] {
        let answer = ask_with(assistant, tool, request.clone()).await;
        assert_eq!(answer["permission"], permission, "{answer}");
    }
}

pub(crate) async fn read_pages(assistant: &Assistant, readings: &Value) -> Value {
    let arguments: Map<String, Value> = readings.as_object().unwrap().clone();
    ask_with(assistant, "read_pages", arguments).await
}

pub(crate) async fn read_every_page(
    assistant: &Assistant,
    read: impl Fn(&[String]) -> Vec<ProposedTransaction>,
) -> usize {
    let mut pages_read = 0;
    let mut answer = read_pages(assistant, &json!({})).await;
    while answer["pages"] != json!([]) {
        assert!(pages_read < MOST_PAGES, "the pages never end");
        pages_read += answer["pages"].as_array().unwrap().len();
        answer = read_pages(assistant, &written_reading(&answer["pages"], &read)).await;
    }
    pages_read
}

pub(crate) async fn export(assistant: &Assistant) -> Value {
    read_every_page(assistant, read_rows).await;
    ask(assistant, "export_statements").await
}
