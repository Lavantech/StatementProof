use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use serde_json::{Value, json};

const WORKSPACE_TOOLS: [&str; 2] = ["read_pages", "export_statements"];

#[tokio::test]
async fn a_workspace_must_be_named_when_there_are_several() {
    let files = BankFiles::new(&["first", "second"]);
    files.add_month("second", 0);
    let both = format!(
        "{}{}",
        files.settings("first", ""),
        files.settings("second", "")
    );
    let assistant = Assistant::connect(&both).await;

    for tool in WORKSPACE_TOOLS {
        assert_eq!(
            assistant.refusal(tool, json!({})).await,
            json!({"error": "workspace_required"})
        );
        assert_eq!(
            assistant.refusal(tool, json!({"workspace": "third"})).await,
            json!({"error": "unknown_workspace"})
        );
    }
    let listed = assistant.ask("list_statements", json!({})).await;
    assert_eq!(listed["workspaces"].as_array().unwrap().len(), 2);
    let exported = assistant
        .ask("export_statements", json!({"workspace": "second"}))
        .await;
    assert_eq!(exported["workspace"], "second");
    assert_eq!(exported["pages_to_read"], 1);
}

#[tokio::test]
async fn unknown_arguments_and_values_are_refused() {
    let files = BankFiles::new(&["home"]);
    let assistant = Assistant::connect(&files.settings("home", "")).await;

    for (tool, arguments) in [
        ("list_statements", json!({"folder": "/"})),
        ("ask_for_folder", json!({})),
        ("read_pages", json!({"approve": true})),
        ("read_pages", json!({"readings": [{"page": "a-1"}]})),
        ("export_statements", json!({"scope": "needs_review"})),
        ("export_statements", json!({"formats": ["pdf"]})),
    ] {
        assert_eq!(assistant.refusal(tool, arguments).await, Value::Null);
    }
}
