use std::path::Path;
use std::process::{Command, Stdio};

use which::which;

use super::{Connection, ModelToMeasure, TASK, finish, last_words};
use crate::server_command::{SERVER_NAME, ServerCommand};
use crate::settings::describe;

const PROGRAM: &str = "claude";

pub(super) fn connect(server: &ServerCommand) -> Result<Connection, String> {
    let Ok(claude) = which(PROGRAM) else {
        return Ok(Connection::NotInstalled);
    };
    let output = Command::new(claude)
        .args(["mcp", "add", "--scope", "user", SERVER_NAME, "--"])
        .arg(&server.program)
        .args(&server.arguments)
        .output()
        .map_err(describe)?;
    if output.status.success() {
        return Ok(Connection::Connected);
    }
    Err(last_words(&output))
}

pub(super) fn let_it_read(
    model: &ModelToMeasure<'_>,
    server: &ServerCommand,
    folder: &Path,
) -> Result<(), String> {
    let claude =
        which(PROGRAM).map_err(|_| "Claude Code is not installed. Install it first".to_owned())?;
    let mut command = Command::new(claude);
    command
        .args(["--print", TASK, "--model", model.name])
        .args(model.effort.iter().flat_map(|effort| ["--effort", effort]))
        .args(["--mcp-config", &server.settings(), "--strict-mcp-config"])
        .args(["--allowedTools", &format!("mcp__{SERVER_NAME}")])
        .args(["--tools", "", "--restricted", "--no-session-persistence"])
        .current_dir(folder)
        .stdin(Stdio::null());
    finish(&mut command, "Claude Code")
}
