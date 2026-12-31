use std::collections::BTreeSet;

use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use crate::shown_forms::without_outbox;
use serde_json::Value;
use statementproof_local_workspace::{Configuration, LocalWorkspace};
use statementproof_mcp_server::{ServerStopped, serve_assistant};

const DOCUMENTED: &str = include_str!("../../../../docs/mcp/README.md");
const IN_WORDS: &str = "[assistant]\nmay_pass_answers = true";
const TOOLS: [&str; 5] = [
    "ask_for_folder",
    "ask_where_to_save",
    "export_statements",
    "list_statements",
    "read_pages",
];
const MOST_CHARACTERS: usize = 2_048;

async fn assistant(files: &BankFiles) -> Assistant {
    Assistant::connect(&files.settings("")).await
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
async fn no_tool_can_approve_or_change_a_transaction() {
    let files = BankFiles::new();
    let tools = Assistant::connect(&without_outbox(&files, ""))
        .await
        .tools()
        .await;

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
            "amount",
            "cannot_read",
            "cash_advance",
            "category",
            "csv",
            "description",
            "everything",
            "exchange_rate",
            "fee",
            "first_line",
            "folder",
            "foreign_amount",
            "foreign_currency",
            "formats",
            "interest",
            "last_line",
            "new_and_corrected",
            "ofx",
            "other_charge",
            "other_credit",
            "page",
            "payment",
            "posting_date",
            "purchase",
            "readings",
            "refund",
            "scope",
            "transaction_date",
            "transactions",
            "type",
            "user_agreed",
            "xlsx"
        ]
    );
}

#[tokio::test]
async fn each_tool_says_whether_it_changes_anything() {
    let files = BankFiles::new();

    for tool in assistant(&files).await.tools().await {
        let hints = tool.annotations.unwrap();
        let is_read_only = tool.name == "list_statements";
        assert_eq!(hints.read_only_hint.unwrap_or(false), is_read_only);
        assert_eq!(hints.destructive_hint.unwrap_or(false), false);
        assert_eq!(hints.idempotent_hint.unwrap_or(is_read_only), true);
        assert_eq!(hints.open_world_hint, Some(false));
    }
}

#[tokio::test]
async fn every_tool_field_and_code_is_documented() {
    let files = BankFiles::new();

    let assistant = Assistant::connect(&without_outbox(&files, IN_WORDS)).await;
    for tool in assistant.tools().await {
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
    let files = BankFiles::new();
    let introduction = assistant(&files).await.introduction();

    assert_eq!(introduction["serverInfo"]["name"], "statementproof");
    assert_eq!(introduction["capabilities"].get("resources"), None);
    let instructions = introduction["instructions"].as_str().unwrap();
    assert!(instructions.contains("You cannot approve"));
    assert!(instructions.contains("Never open") && instructions.contains("Never guess"));
    assert!(instructions.contains("Never make up a missing value"));
    assert!(instructions.contains("Never ask the user for a missing value yourself"));
    assert!(!instructions.contains("answer_questions"));
}

#[tokio::test]
async fn the_tool_that_passes_answers_exists_only_when_the_owner_allows_it() {
    let files = BankFiles::new();
    let assistant = Assistant::connect(&without_outbox(&files, IN_WORDS)).await;

    let tools = assistant.tools().await;
    let tool = tools.iter().find(|tool| tool.name == "answer_questions");
    let mut inputs = BTreeSet::new();
    names_in(&tool.unwrap().schema_as_json_value(), &mut inputs);

    assert_eq!(tools.len(), TOOLS.len() + 1);
    assert_eq!(
        inputs.into_iter().collect::<Vec<_>>(),
        [
            "answers",
            "csv",
            "folder",
            "formats",
            "ofx",
            "question_id",
            "xlsx"
        ]
    );
    let introduction = assistant.introduction();
    let instructions = introduction["instructions"].as_str().unwrap();
    assert!(instructions.contains("answers to answer_questions"));
}

#[tokio::test]
async fn an_assistant_that_cuts_long_texts_still_gets_all_of_them() {
    let files = BankFiles::new();
    let assistant = Assistant::connect(&without_outbox(&files, IN_WORDS)).await;

    let introduction = assistant.introduction();
    let instructions = introduction["instructions"].as_str().unwrap();
    assert!(
        instructions.len() <= MOST_CHARACTERS,
        "{}",
        instructions.len()
    );
    for tool in assistant.tools().await {
        let length = tool.description.unwrap().len();
        assert!(length <= MOST_CHARACTERS, "{}: {length}", tool.name);
    }
}

#[tokio::test]
async fn the_server_stops_when_the_assistant_leaves() {
    let files = BankFiles::new();

    assert_eq!(assistant(&files).await.leave().await, Ok(()));
}

#[tokio::test]
async fn something_that_is_not_an_assistant_is_refused() {
    let files = BankFiles::new();
    let configuration = Configuration::parse(&files.settings("")).unwrap();
    let workspace = LocalWorkspace::open(configuration).unwrap();

    let stopped = serve_assistant(workspace, tokio::io::empty(), tokio::io::sink()).await;

    assert_eq!(stopped, Err(ServerStopped));
}
