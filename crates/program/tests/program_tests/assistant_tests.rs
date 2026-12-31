use std::fs;

use serde_json::json;
use statementproof_pdf_drawing::draw_pages;

use crate::assistant::{ask, connect};
use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::printed_rows::read_rows;
use crate::program::{Configured, start_problem};
use crate::reading_assistant::{export, read_every_page, read_pages};
use crate::synthetic_statement::text_of;
use crate::written_reading::written_reading;

#[tokio::test]
async fn an_assistant_processes_and_exports_statements_through_the_program() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.add_month("home", 1);
    let wrong = text_of(2).replace("$4.25", "$4.26");
    files.write("home", "wrong.pdf", draw_pages(&[wrong]));
    let configured = Configured::new(files);
    let assistant = connect(&configured.path).await;

    let exported = export(&assistant).await;

    assert_eq!(exported["exports"].as_array().unwrap().len(), 2);
    assert_eq!(exported["waiting"].as_array().unwrap().len(), 1);
    assert_eq!(
        exported["waiting"][0]["causes"],
        json!(["balance_change_differs"])
    );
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
    export(&first).await;
    let before = ask(&first, "list_statements").await;
    first.cancel().await.unwrap();

    let second = connect(&configured.path).await;

    assert_eq!(ask(&second, "list_statements").await, before);
    let exported = ask(&second, "export_statements").await;
    assert_eq!(exported["exports"], json!([]));
    assert_eq!(read_every_page(&second, read_rows).await, 0);
}

#[tokio::test]
async fn a_page_that_a_lost_assistant_read_is_not_read_again() {
    let files = BankFiles::new(&["home"]);
    let first_page = text_of(0).replace("SYNTHETIC SHOP|$615.50", "SYNTHETIC SHOP|$600.00");
    let second_page = "Trans date|Post date|Description|Amount (CAD)\n\
        Jan 17|Jan 18|SYNTHETIC HOTEL|$15.50";
    let pages = [first_page.as_str(), second_page];
    files.write("home", "two-pages.pdf", draw_pages(&pages));
    let configured = Configured::new(files);
    let first = connect(&configured.path).await;
    let found = read_pages(&first, &json!({})).await;
    let reading = written_reading(&json!([found["pages"][0]]), read_rows);
    assert_eq!(read_pages(&first, &reading).await["accepted"], 1);
    first.cancel().await.unwrap();

    let second = connect(&configured.path).await;

    assert_eq!(read_every_page(&second, read_rows).await, 1);
    let exported = ask(&second, "export_statements").await;
    assert_eq!(exported["exports"][0]["transactions"], 3);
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
