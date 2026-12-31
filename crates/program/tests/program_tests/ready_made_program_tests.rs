use std::env;
use std::fs;
use std::process::Command;

use serde_json::json;
use tokio::process::Command as AssistantCommand;
use toml_edit::DocumentMut;

use crate::assistant::{ask_with, start};
use crate::home::Home;
use crate::reading_assistant::export;
use crate::synthetic_statement::pdf_of;

const INSTALLER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/install.sh");
const RELEASE: &str = "STATEMENTPROOF_RELEASE";

#[tokio::test]
#[ignore = "needs the program from scripts/build_program.sh"]
async fn a_new_user_installs_connects_and_exports_a_statement() {
    let release = env::var(RELEASE).unwrap();
    let home = Home::new();
    fs::create_dir(home.path(".codex")).unwrap();
    let downloads = home.path("Downloads/statements");
    fs::create_dir_all(&downloads).unwrap();
    fs::write(downloads.join("one.pdf"), pdf_of(0)).unwrap();

    let mut install = Command::new("sh");
    install.arg(INSTALLER).env("HOME", home.folder());
    assert!(install.env(RELEASE, release).status().unwrap().success());
    let mut setup = Command::new(home.path(".local/bin/statementproof"));
    setup.arg("setup").env_clear().env("HOME", home.folder());
    assert!(setup.status().unwrap().success());

    let settings = fs::read_to_string(home.path(".codex/config.toml")).unwrap();
    let settings: DocumentMut = settings.parse().unwrap();
    let server = &settings["mcp_servers"]["statementproof"];
    let arguments = server["args"].as_array().unwrap().iter();
    let mut program = AssistantCommand::new(server["command"].as_str().unwrap());
    program.args(arguments.map(|argument| argument.as_str().unwrap()));
    program.env_clear().env("HOME", home.folder());
    let assistant = start(program).await;
    let named = json!({ "folder": "~/Downloads/statements", "user_agreed": true });
    for _ in ["the question", "the answer"] {
        ask_with(
            &assistant,
            "ask_for_folder",
            named.as_object().unwrap().clone(),
        )
        .await;
    }
    let exported = export(&assistant).await;
    assistant.cancel().await.unwrap();

    assert_eq!(exported["exports"].as_array().unwrap().len(), 1);
    let exports = fs::read_dir(home.path("StatementProof/exports")).unwrap();
    assert_eq!(exports.count(), 1);
}
