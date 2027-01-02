use std::path::Path;
use std::process::{Command, Stdio};

use etcetera::home_dir;
use toml_edit::{Array, DocumentMut, Entry, Item, Table, TableLike, Value, value};
use which::which;

use super::settings_file::{UNEXPECTED_FORM, change};
use super::{Connection, ModelToMeasure, TASK, finish};
use crate::server_command::{SERVER_NAME, ServerCommand};
use crate::settings::describe;

const PROGRAM: &str = "codex";
const FILE: &str = "config.toml";
const SECONDS_TO_ANSWER_A_FORM: i64 = 600;

pub(super) fn connect(server: &ServerCommand) -> Result<Connection, String> {
    let folder = home_dir().map_err(describe)?.join(".codex");
    if !folder.is_dir() {
        return Ok(Connection::NotInstalled);
    }
    change(&folder.join(FILE), |settings| add(server, settings))?;
    Ok(Connection::Connected)
}

pub(super) fn let_it_read(
    model: &ModelToMeasure<'_>,
    server: &ServerCommand,
    folder: &Path,
) -> Result<(), String> {
    let codex =
        which(PROGRAM).map_err(|_| "Codex is not installed. Install it first".to_owned())?;
    let program = Value::from(&server.program);
    let arguments = Value::from(Array::from_iter(&server.arguments));
    let mut command = Command::new(codex);
    command
        .args(["exec", TASK, "--model", model.name])
        .args(model.effort.iter().flat_map(|effort| ["--effort", effort]))
        .args(["--ignore-user-config", "--ignore-rules", "--ephemeral"])
        .args(["--skip-git-repo-check", "--sandbox", "read-only"])
        .args(["--disable", "shell_tool", "--web-search", "disabled"])
        .args(["--config", &setting("command", &program)])
        .args(["--config", &setting("args", &arguments)])
        .args([
            "--config",
            &setting("default_tools_approval_mode", &"approve".into()),
        ])
        .current_dir(folder)
        .stdin(Stdio::null());
    finish(&mut command, "Codex")
}

fn setting(name: &str, value: &Value) -> String {
    format!("mcp_servers.{SERVER_NAME}.{name}={value}")
}

fn add(server: &ServerCommand, settings: &str) -> Result<String, String> {
    let mut settings: DocumentMut = settings.parse().map_err(describe)?;
    let servers = table(settings.entry("mcp_servers"))?;
    let entry = table(servers.entry(SERVER_NAME))?;
    entry.insert("command", value(&server.program));
    entry.insert("args", value(Array::from_iter(&server.arguments)));
    entry
        .entry("tool_timeout_sec")
        .or_insert(value(SECONDS_TO_ANSWER_A_FORM));
    Ok(settings.to_string())
}

fn table(entry: Entry<'_>) -> Result<&mut dyn TableLike, String> {
    let mut missing = Table::new();
    missing.set_implicit(true);
    let table = entry.or_insert(Item::Table(missing)).as_table_like_mut();
    table.ok_or_else(|| UNEXPECTED_FORM.to_owned())
}
