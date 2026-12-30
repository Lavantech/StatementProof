use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::assistant::{ask, connect, process};

const FOLDER: &str = "STATEMENTPROOF_ACCEPTANCE_FOLDER";
const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn real_statements() -> PathBuf {
    assert!(
        env::var_os("CI").is_none(),
        "real statements never belong in CI"
    );
    let folder = env::var_os(FOLDER).unwrap_or_else(|| panic!("{FOLDER} names no folder"));
    let folder = fs::canonicalize(folder).unwrap();
    assert!(
        !folder.starts_with(fs::canonicalize(REPOSITORY).unwrap()),
        "real statements never belong in the repository"
    );
    folder
}

fn configure(statements: &Path, results: &TempDir) -> PathBuf {
    let results = fs::canonicalize(results.path()).unwrap();
    for folder in ["outbox", "state"] {
        fs::create_dir(results.join(folder)).unwrap();
    }
    let configuration = results.join("statementproof.toml");
    let settings = format!(
        "[workspaces.acceptance]\n\
        statements = [{statements:?}]\n\
        outbox = {:?}\n\
        state = {:?}\n",
        results.join("outbox"),
        results.join("state"),
    );
    fs::write(&configuration, settings).unwrap();
    configuration
}

fn sum(entries: &Value) -> u64 {
    let entries = entries.as_array().unwrap();
    entries
        .iter()
        .map(|entry| entry["transactions"].as_u64().unwrap())
        .sum()
}

#[tokio::test]
#[ignore = "reads real statements from the folder named in STATEMENTPROOF_ACCEPTANCE_FOLDER"]
async fn every_real_csv_statement_is_recorded_and_exported_once() {
    let results = tempfile::tempdir().unwrap();
    let assistant = connect(&configure(&real_statements(), &results)).await;

    let first = process(&assistant).await;
    let waiting = ask(&assistant, "list_review_items").await;
    let (without_csv, unexpected): (Vec<&Value>, Vec<&Value>) = waiting["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["causes"])
        .partition(|causes| **causes == json!(["ai_needed"]));
    let known = ask(&assistant, "list_statements").await;
    let recorded = &known["workspaces"][0]["recorded_statements"];
    let exported = ask(&assistant, "export_statements").await;
    println!(
        "{} statements recorded, {} transactions exported, \
        {} PDFs without a CSV not checked because they need an AI model",
        first["recorded"],
        sum(&exported["exports"]),
        without_csv.len()
    );

    assert_eq!(unexpected, [&Value::Null; 0]);
    assert_ne!(first["recorded"], 0);
    assert_eq!(sum(&exported["exports"]), sum(recorded));
    let files = fs::read_dir(results.path().join("outbox")).unwrap().count();
    assert_eq!(first["recorded"], files);
    assert_eq!(process(&assistant).await["unchanged"], first["recorded"]);
    let again = ask(&assistant, "export_statements").await;
    assert_eq!(again["exports"].as_array().unwrap().len(), 0);
    assistant.cancel().await.unwrap();
}
