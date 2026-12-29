use std::fs;

use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::Value;

use crate::bank_files::{BankFiles, pdf_of};
use crate::file_names::file_names;
use crate::program::{Configured, PROGRAM, start_problem};

const MANY_MONTHS: usize = 60;

async fn ask(assistant: &RunningService<RoleClient, ()>, tool: &'static str) -> Value {
    let answer = assistant.call_tool(CallToolRequestParams::new(tool)).await;
    answer.unwrap().structured_content.unwrap()
}

async fn process(assistant: &RunningService<RoleClient, ()>) -> Value {
    ask(assistant, "process_statements").await;
    loop {
        let status = ask(assistant, "get_status").await;
        if status["state"] != "running" {
            return status;
        }
    }
}

async fn connect(configured: &Configured) -> RunningService<RoleClient, ()> {
    let mut command = tokio::process::Command::new(PROGRAM);
    command.arg("mcp").arg("--config").arg(&configured.path);
    ().serve(TokioChildProcess::new(command).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn an_assistant_processes_and_exports_statements_through_the_program() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.add_month("home", 1);
    files.write("home", "alone.pdf", pdf_of(2));
    let configured = Configured::new(files);
    let assistant = connect(&configured).await;

    let status = process(&assistant).await;
    let review = ask(&assistant, "list_review_items").await;
    let exported = ask(&assistant, "export_ofx").await;

    assert_eq!(status["recorded"], 2);
    assert_eq!(status["needs_review"], 1);
    assert_eq!(
        review["items"][0]["causes"],
        serde_json::json!(["ai_needed"])
    );
    assert_eq!(exported["exports"].as_array().unwrap().len(), 2);
    let outbox = file_names(&configured.files.folder("home", "outbox"));
    assert_eq!(outbox.len(), 2);
    assistant.cancel().await.unwrap();
}

#[tokio::test]
async fn a_restart_remembers_what_was_recorded_and_exported() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let configured = Configured::new(files);
    let first = connect(&configured).await;
    let before = process(&first).await;
    ask(&first, "export_ofx").await;
    first.cancel().await.unwrap();

    let second = connect(&configured).await;

    assert_eq!(ask(&second, "get_status").await, before);
    assert_eq!(process(&second).await["unchanged"], 1);
    let exported = ask(&second, "export_ofx").await;
    assert_eq!(exported["exports"], serde_json::json!([]));
}

#[tokio::test]
async fn a_job_cut_off_by_a_lost_assistant_continues_later() {
    let files = BankFiles::new(&["home"]);
    for month in 0..MANY_MONTHS {
        files.add_month("home", month);
    }
    let configured = Configured::new(files);
    let first = connect(&configured).await;
    let started = ask(&first, "process_statements").await;
    first.cancel().await.unwrap();

    let second = connect(&configured).await;

    assert_eq!(ask(&second, "get_status").await["state"], "interrupted");
    let continued = ask(&second, "process_statements").await;
    assert_eq!(continued["job_id"], started["job_id"]);
    assert_eq!(continued["is_continued"], true);
    assert_eq!(process(&second).await["recorded"], MANY_MONTHS);
}

#[test]
fn a_problem_at_the_start_is_explained_outside_the_protocol() {
    let configured = Configured::new(BankFiles::new(&["home"]));
    let missing = configured.path.with_extension("missing");
    assert_eq!(
        start_problem("mcp", &missing),
        "syncengine: the configuration file cannot be read\n"
    );

    fs::remove_dir(configured.files.folder("home", "outbox")).unwrap();
    assert!(
        start_problem("mcp", &configured.path).starts_with("syncengine: cannot open the folder /")
    );
}

#[test]
fn a_connection_that_never_becomes_an_assistant_is_a_failure() {
    let configured = Configured::new(BankFiles::new(&["home"]));

    assert_eq!(
        start_problem("mcp", &configured.path),
        "syncengine: the connection to the assistant failed\n"
    );
}
