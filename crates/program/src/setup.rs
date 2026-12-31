use std::io::{self, Write};
use std::path::{Path, PathBuf, absolute};

use clap::Args;

use crate::claude_code::{Connection, connect};
use crate::open_folders;
use crate::server_command::ServerCommand;
use crate::settings::{describe, open_processor, read_configuration};

#[derive(Args)]
pub(crate) struct WantedSetup {
    #[arg(
        long,
        env = "STATEMENTPROOF_CONFIG",
        help = "Your configuration file, if it is not at the usual place"
    )]
    config: Option<PathBuf>,
    #[arg(long, help = "Leave the settings of Claude Code as they are")]
    skip_claude_code: bool,
}

pub(crate) fn set_up(wanted: &WantedSetup) -> Result<(), String> {
    let config = wanted.config.as_ref().map(absolute).transpose();
    let config = config.map_err(describe)?;
    let config = config.as_deref();
    let configuration = read_configuration(config)?;
    open_processor(&configuration)?;
    let mut parts: Vec<String> = Vec::new();
    for workspace in configuration.workspaces.values() {
        let exports = workspace.folders.outbox.display();
        parts.push(format!("Exported files appear in {exports}"));
    }
    parts.extend(open_folders::warnings(&configuration).map_err(describe)?);
    parts.extend(connections(wanted, config)?);
    writeln!(io::stdout(), "{}", parts.join("\n\n")).map_err(describe)
}

fn connections(wanted: &WantedSetup, config: Option<&Path>) -> Result<Vec<String>, String> {
    let command = ServerCommand::new(config)?;
    let mut parts = Vec::new();
    if !wanted.skip_claude_code {
        parts.push(explain(&connect(&command)));
    }
    parts.push("Another assistant needs this in its MCP settings:".to_owned());
    parts.push(command.settings());
    Ok(parts)
}

fn explain(connection: &Connection) -> String {
    match connection {
        Connection::Connected => "Connected Claude Code. Start a new conversation and say:\n\
            Process all the statements in ~/Downloads/statements"
            .to_owned(),
        Connection::NotInstalled => "Claude Code is not installed.".to_owned(),
        Connection::NotChanged(reason) => format!("Claude Code was not changed: {reason}"),
    }
}
