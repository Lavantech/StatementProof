use std::collections::BTreeSet;

use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use serde_json::Value;
use statementproof_local_processor::{Configuration, LocalProcessor};
use statementproof_mcp_server::{ServerStopped, serve_assistant};

const DOCUMENTED: &str = include_str!("../../../../docs/mcp/README.md");
const TOOLS: [&str; 5] = [
    "export_ofx",
    "get_status",
    "list_review_items",
    "list_statements",
    "process_statements",
];

async fn assistant(files: &BankFiles) -> Assistant {
    Assistant::connect(&files.settings("home", "")).await
}

fn names_in(schema: &Value, names: &mut BTreeSet<String>) {
    match schema {
        Value::Object(object) => {
            if let Some(Value::Object(properties)) = object.get("properties") {
                names.extend(properties.keys().cloned());
            }
            if let Some(Value::Array(values)) = object.get("enum") {
                names.extend(values.iter().filter_map(Value::as_str).map(str::to_owned));
            }
            if let Some(Value::String(value)) = object.get("const") {
                names.insert(value.clone());
            }
            for nested in object.values() {
                names_in(nested, names);
            }
        }
        Value::Array(items) => {
            for item in items {
                names_in(item, names);
            }
        }
        _ => {}
    }
}

#[tokio::test]
async fn there_are_five_tools_and_none_can_approve_or_change_a_transaction() {
    let files = BankFiles::new(&["home"]);
    let tools = assistant(&files).await.tools().await;

    let mut names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    names.sort_unstable();
    assert_eq!(names, TOOLS);
    let mut inputs = BTreeSet::new();
    for tool in &tools {
        names_in(&tool.schema_as_json_value(), &mut inputs);
    }
    assert_eq!(
        inputs.into_iter().collect::<Vec<_>>(),
        [
            "everything",
            "job_id",
            "new_and_corrected",
            "scope",
            "workspace"
        ]
    );
}

#[tokio::test]
async fn each_tool_says_whether_it_changes_anything() {
    let files = BankFiles::new(&["home"]);

    for tool in assistant(&files).await.tools().await {
        let hints = tool.annotations.unwrap();
        let is_read_only =
            ["get_status", "list_review_items", "list_statements"].contains(&&*tool.name);
        assert_eq!(hints.read_only_hint.unwrap_or(false), is_read_only);
        assert_eq!(hints.destructive_hint.unwrap_or(false), false);
        assert_eq!(hints.idempotent_hint.unwrap_or(is_read_only), true);
        let may_ask_a_cloud_model = tool.name == "process_statements";
        assert_eq!(hints.open_world_hint, Some(may_ask_a_cloud_model));
    }
}

#[tokio::test]
async fn every_tool_field_and_code_is_documented() {
    let files = BankFiles::new(&["home"]);

    for tool in assistant(&files).await.tools().await {
        let mut names = BTreeSet::from([tool.name.to_string()]);
        names_in(&tool.schema_as_json_value(), &mut names);
        let output = Value::Object((*tool.output_schema.unwrap()).clone());
        names_in(&output, &mut names);
        for name in names {
            assert!(DOCUMENTED.contains(&format!("`{name}`")), "{name}");
        }
    }
}

#[tokio::test]
async fn the_assistant_is_told_that_it_cannot_approve_anything() {
    let files = BankFiles::new(&["home"]);
    let introduction = assistant(&files).await.introduction();

    assert_eq!(introduction["serverInfo"]["name"], "statementproof");
    assert_eq!(introduction["capabilities"].get("resources"), None);
    let instructions = introduction["instructions"].as_str().unwrap();
    assert!(instructions.contains("You cannot approve"));
    assert!(instructions.contains("Never open") && instructions.contains("never by you"));
    assert!(instructions.contains("only they can resolve it, on the review page"));
}

#[tokio::test]
async fn the_server_stops_when_the_assistant_leaves() {
    let files = BankFiles::new(&["home"]);

    assert_eq!(assistant(&files).await.leave().await, Ok(()));
}

#[tokio::test]
async fn something_that_is_not_an_assistant_is_refused() {
    let files = BankFiles::new(&["home"]);
    let configuration = Configuration::parse(&files.settings("home", "")).unwrap();
    let processor = LocalProcessor::open(&configuration).unwrap();

    let stopped = serve_assistant(processor, tokio::io::empty(), tokio::io::sink()).await;

    assert_eq!(stopped, Err(ServerStopped));
}
