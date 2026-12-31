use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use serde_json::{Value, json};

#[tokio::test]
async fn unknown_arguments_and_values_are_refused() {
    let files = BankFiles::new();
    let assistant = Assistant::connect(&files.settings("")).await;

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
