use std::env;

use serde_json::Value;
use tokio::process::Command;
use toml_edit::DocumentMut;

use crate::assistant::{ask, start};
use crate::home::Home;
use crate::printed_rows::read_rows;
use crate::reading_assistant::read_every_page;
use crate::right_reading::read_right;

const SETTINGS: &str = "STATEMENTPROOF_TEST_MCP_SETTINGS";
const MODEL: &str = "STATEMENTPROOF_TEST_MODEL";

pub(crate) const PERFECT: &str = "perfect";
pub(crate) const WEAK: &str = "weak";

pub(crate) fn home_with_claude_code() -> Home {
    Home::with_program("claude", &read_as("--mcp-config"))
}

pub(crate) fn home_with_codex() -> Home {
    Home::with_program("codex", &read_as("--config"))
}

fn read_as(option_with_settings: &str) -> String {
    let this_program = env::current_exe().unwrap();
    format!(
        "pwd -P >\"$HOME/folder\"\n\
        printf '%s\\n' \"$@\" >\"$HOME/arguments\"\n\
        for argument; do\n\
        case \"$before\" in\n\
        {option_with_settings}) export {SETTINGS}=\"${SETTINGS}$argument\n\" ;;\n\
        --model) export {MODEL}=\"$argument\" ;;\n\
        esac\n\
        before=$argument\n\
        done\n\
        exec {this_program:?} --exact fake_assistants::exports_every_statement"
    )
}

#[tokio::test]
async fn exports_every_statement() {
    let Ok(settings) = env::var(SETTINGS) else {
        return;
    };
    let (program, arguments) = server_in(&settings);
    let mut command = Command::new(program);
    command.args(arguments);
    let read = match env::var(MODEL).unwrap().as_str() {
        PERFECT => read_right,
        WEAK => read_rows,
        unknown => panic!("there is no model {unknown}"),
    };

    let assistant = start(command).await;
    read_every_page(&assistant, read).await;
    ask(&assistant, "export_statements").await;
    assistant.cancel().await.unwrap();
}

fn server_in(settings: &str) -> (String, Vec<String>) {
    if let Ok(settings) = serde_json::from_str::<Value>(settings) {
        let server = &settings["mcpServers"]["statementproof"];
        let arguments = serde_json::from_value(server["args"].clone()).unwrap();
        return (server["command"].as_str().unwrap().to_owned(), arguments);
    }
    let settings: DocumentMut = settings.parse().unwrap();
    let server = &settings["mcp_servers"]["statementproof"];
    let arguments = server["args"].as_array().unwrap().iter();
    let arguments = arguments.map(|argument| argument.as_str().unwrap().to_owned());
    (
        server["command"].as_str().unwrap().to_owned(),
        arguments.collect(),
    )
}
