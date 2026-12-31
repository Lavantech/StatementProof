use std::path::Path;
use std::process::{Command, Output, Stdio};

use which::which;

use crate::server_command::{SERVER_NAME, ServerCommand};
use crate::settings::describe;

const PROGRAM: &str = "claude";
const TASK: &str = "Export all my statements with StatementProof. I cannot answer questions now, \
    so stop when nothing but questions for me is left.";

pub(crate) enum Connection {
    Connected,
    NotInstalled,
    NotChanged(String),
}

pub(crate) fn connect(server: &ServerCommand) -> Connection {
    let Ok(claude) = which(PROGRAM) else {
        return Connection::NotInstalled;
    };
    let added = Command::new(claude)
        .args(["mcp", "add", "--scope", "user", SERVER_NAME, "--"])
        .arg(&server.program)
        .args(&server.arguments)
        .output();
    match added {
        Ok(output) if output.status.success() => Connection::Connected,
        Ok(output) => Connection::NotChanged(last_words(&output)),
        Err(error) => Connection::NotChanged(error.to_string()),
    }
}

pub(crate) fn let_it_read(
    model: &str,
    server: &ServerCommand,
    folder: &Path,
) -> Result<(), String> {
    let claude =
        which(PROGRAM).map_err(|_| "Claude Code is not installed. Install it first".to_owned())?;
    let output = Command::new(claude)
        .args(["--print", TASK, "--model", model])
        .args(["--mcp-config", &server.settings(), "--strict-mcp-config"])
        .args(["--allowedTools", &format!("mcp__{SERVER_NAME}")])
        .args(["--tools", "", "--restricted", "--no-session-persistence"])
        .current_dir(folder)
        .stdin(Stdio::null())
        .output()
        .map_err(describe)?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!("Claude Code stopped: {}", last_words(&output)))
}

fn last_words(output: &Output) -> String {
    let written = if output.stderr.is_empty() {
        &output.stdout
    } else {
        &output.stderr
    };
    String::from_utf8_lossy(written).trim().to_owned()
}
