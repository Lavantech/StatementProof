use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::assistant::{ask, connect};
use serde_json::{Value, json};

const FOLDER: &str = "STATEMENTPROOF_ACCEPTANCE_FOLDER";
const MODEL: &str = "STATEMENTPROOF_ACCEPTANCE_MODEL";
const TASK: &str = "Export all my statements with StatementProof. Do not ask me anything.";
const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn named_in(variable: &str) -> PathBuf {
    let path = env::var_os(variable).unwrap_or_else(|| panic!("{variable} is not set"));
    fs::canonicalize(path).unwrap()
}

fn real_statements() -> PathBuf {
    assert!(
        env::var_os("CI").is_none(),
        "real statements never belong in CI"
    );
    let folder = named_in(FOLDER);
    assert!(
        !folder.starts_with(fs::canonicalize(REPOSITORY).unwrap()),
        "real statements never belong in the repository"
    );
    folder
}

fn configure(statements: &Path, results: &Path) -> PathBuf {
    for folder in ["outbox", "state"] {
        fs::create_dir(results.join(folder)).unwrap();
    }
    let configuration = results.join("statementproof.toml");
    let settings = format!(
        "[workspaces.acceptance]\nstatements = [{statements:?}]\noutbox = {:?}\nstate = {:?}\n",
        results.join("outbox"),
        results.join("state"),
    );
    fs::write(&configuration, settings).unwrap();
    configuration
}

fn let_claude_code_export(model: &str, configuration: &Path) {
    let server = json!({
        "command": env!("CARGO_BIN_EXE_statementproof"),
        "args": ["mcp", "--config", configuration],
    });
    let servers = json!({ "mcpServers": { "statementproof": server } });
    let finished = Command::new("claude")
        .args(["--print", TASK, "--model", model])
        .args(["--mcp-config", &servers.to_string(), "--strict-mcp-config"])
        .args(["--allowedTools", "mcp__statementproof"])
        .args(["--tools", "", "--restricted", "--no-session-persistence"])
        .current_dir(configuration.parent().unwrap())
        .stdin(Stdio::null())
        .status();
    assert!(finished.unwrap().success());
}

#[tokio::test]
#[ignore = "has Claude Code read real statements"]
async fn every_real_statement_is_recorded_and_exported_once() {
    let model = env::var(MODEL).unwrap_or_else(|_| panic!("{MODEL} is not set"));
    let folder = tempfile::tempdir().unwrap();
    let results = fs::canonicalize(folder.path()).unwrap();
    let configuration = configure(&real_statements(), &results);

    let_claude_code_export(&model, &configuration);

    let assistant = connect(&configuration).await;
    let again = ask(&assistant, "export_statements").await;
    let waiting = again["waiting"].as_array().unwrap().iter();
    let causes: Vec<&Value> = waiting.map(|item| &item["causes"]).collect();
    assert_eq!(causes, [&Value::Null; 0]);
    assert_eq!(again["exports"], json!([]));
    let listed = ask(&assistant, "list_statements").await;
    let statements = &listed["workspaces"][0]["files"]["pdf"];
    println!("{statements} statements exported");
    assert_ne!(*statements, 0);
    let files = fs::read_dir(results.join("outbox")).unwrap().count();
    assert_eq!(*statements, files);
    assistant.cancel().await.unwrap();
}
