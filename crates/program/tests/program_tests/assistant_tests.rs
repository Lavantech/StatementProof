use std::fs;

use crate::assistant::{ask, connect, process};
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::file_names::file_names;
use crate::program::{Configured, start_problem};
use crate::synthetic_statement::pdf_of;

#[tokio::test]
async fn an_assistant_processes_and_exports_statements_through_the_program() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.add_month("home", 1);
    files.write("home", "alone.pdf", pdf_of(2));
    let configured = Configured::new(files);
    let assistant = connect(&configured.path).await;

    let status = process(&assistant).await;
    let review = ask(&assistant, "list_review_items").await;
    let exported = ask(&assistant, "export_statements").await;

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
    let first = connect(&configured.path).await;
    let before = process(&first).await;
    ask(&first, "export_statements").await;
    first.cancel().await.unwrap();

    let second = connect(&configured.path).await;

    assert_eq!(ask(&second, "get_status").await, before);
    assert_eq!(process(&second).await["unchanged"], 1);
    let exported = ask(&second, "export_statements").await;
    assert_eq!(exported["exports"], serde_json::json!([]));
}

#[tokio::test]
async fn a_job_cut_off_by_a_lost_assistant_continues_later() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "alone.pdf", pdf_of(0));
    let ollama = FakeOllama::start(Mood::Right);
    let configured = Configured::with(files, &ollama.settings());
    let first = connect(&configured.path).await;
    let unanswered = ollama.hold_answers();
    let started = ask(&first, "process_statements").await;
    first.cancel().await.unwrap();
    drop(unanswered);

    let second = connect(&configured.path).await;

    assert_eq!(ask(&second, "get_status").await["state"], "interrupted");
    let continued = ask(&second, "process_statements").await;
    assert_eq!(continued["job_id"], started["job_id"]);
    assert_eq!(continued["is_continued"], true);
    assert_eq!(process(&second).await["recorded"], 1);
}

#[test]
fn a_problem_at_the_start_is_explained_outside_the_protocol() {
    let configured = Configured::new(BankFiles::new(&["home"]));
    let missing = configured.path.with_extension("missing");
    assert_eq!(
        start_problem("mcp", &missing),
        "statementproof: the configuration file cannot be read\n"
    );

    fs::remove_dir(configured.files.folder("home", "outbox")).unwrap();
    assert!(
        start_problem("mcp", &configured.path)
            .starts_with("statementproof: cannot open the folder /")
    );
}

#[test]
fn a_connection_that_never_becomes_an_assistant_is_a_failure() {
    let configured = Configured::new(BankFiles::new(&["home"]));

    assert_eq!(
        start_problem("mcp", &configured.path),
        "statementproof: the connection to the assistant failed\n"
    );
}
