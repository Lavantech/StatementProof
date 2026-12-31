use std::env;

use serde_json::Value;
use tokio::process::Command;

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
    let this_program = env::current_exe().unwrap();
    Home::with_claude_code(&format!(
        "pwd -P >\"$HOME/folder\"\n\
        printf '%s\\n' \"$@\" >\"$HOME/arguments\"\n\
        for argument; do\n\
        case \"$before\" in\n\
        --mcp-config) export {SETTINGS}=\"$argument\" ;;\n\
        --model) export {MODEL}=\"$argument\" ;;\n\
        esac\n\
        before=$argument\n\
        done\n\
        exec {this_program:?} --exact fake_claude_code::exports_every_statement"
    ))
}

#[tokio::test]
async fn exports_every_statement() {
    let Ok(settings) = env::var(SETTINGS) else {
        return;
    };
    let settings: Value = serde_json::from_str(&settings).unwrap();
    let server = &settings["mcpServers"]["statementproof"];
    let arguments: Vec<String> = serde_json::from_value(server["args"].clone()).unwrap();
    let mut command = Command::new(server["command"].as_str().unwrap());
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
