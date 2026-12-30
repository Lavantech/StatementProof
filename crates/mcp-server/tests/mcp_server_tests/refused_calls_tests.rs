use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use serde_json::{Value, json};

const WORKSPACE_TOOLS: [&str; 4] = [
    "process_statements",
    "get_status",
    "list_review_items",
    "export_statements",
];
const JOB_TOOLS: [&str; 2] = ["get_status", "list_review_items"];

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
    let started = assistant
        .ask("process_statements", json!({"workspace": "second"}))
        .await;
    assert_eq!(started["workspace"], "second");
    assert_eq!(started["total"], 1);
}

#[tokio::test]
async fn a_job_of_another_workspace_stays_hidden() {
    let files = BankFiles::new(&["first", "second"]);
    files.add_month("first", 0);
    let both = format!(
        "{}{}",
        files.settings("first", ""),
        files.settings("second", "")
    );
    let assistant = Assistant::connect(&both).await;
    let started = assistant
        .ask("process_statements", json!({"workspace": "first"}))
        .await;

    for tool in JOB_TOOLS {
        let asked = json!({"workspace": "second", "job_id": started["job_id"]});
        assert_eq!(
            assistant.refusal(tool, asked).await,
            json!({"error": "unknown_job"})
        );
    }
}

#[tokio::test]
async fn a_job_that_does_not_exist_is_reported() {
    let files = BankFiles::new(&["home"]);
    let assistant = Assistant::connect(&files.settings("home", "")).await;

    for tool in JOB_TOOLS {
        assert_eq!(
            assistant.refusal(tool, json!({})).await,
            json!({"error": "no_job_yet"})
        );
        for id in ["not-a-job", &"0".repeat(32)] {
            assert_eq!(
                assistant.refusal(tool, json!({"job_id": id})).await,
                json!({"error": "unknown_job"})
            );
        }
    }
}

#[tokio::test]
async fn unknown_arguments_and_values_are_refused() {
    let files = BankFiles::new(&["home"]);
    let assistant = Assistant::connect(&files.settings("home", "")).await;

    for (tool, arguments) in [
        ("list_statements", json!({"folder": "/"})),
        ("process_statements", json!({"path": "/"})),
        ("get_status", json!({"job_id": 1})),
        ("list_review_items", json!({"approve": true})),
        ("export_statements", json!({"scope": "needs_review"})),
        ("export_statements", json!({"formats": ["pdf"]})),
    ] {
        assert_eq!(assistant.refusal(tool, arguments).await, Value::Null);
    }
}
