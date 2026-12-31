use std::io::{self, Write};
use std::path::{PathBuf, absolute};

use clap::{Args, ValueEnum};

use crate::assistants::Assistant;
use crate::open_folders;
use crate::server_command::ServerCommand;
use crate::settings::{describe, open_processor, read_configuration};

const FIRST_REQUEST: &str = "Restart your assistant, start a new conversation and say:\n\
    Process all the statements in ~/Downloads/statements";

#[derive(Args)]
pub(crate) struct WantedSetup {
    #[arg(
        long,
        env = "STATEMENTPROOF_CONFIG",
        help = "Your configuration file, if it is not at the usual place"
    )]
    config: Option<PathBuf>,
    #[arg(
        long,
        value_name = "ASSISTANT",
        help = "Leave the settings of this assistant as they are"
    )]
    skip: Vec<Assistant>,
}

pub(crate) fn set_up(wanted: &WantedSetup) -> Result<(), String> {
    let config = wanted.config.as_ref().map(absolute).transpose();
    let config = config.map_err(describe)?;
    let configuration = read_configuration(config.as_deref())?;
    open_processor(&configuration)?;
    let server = ServerCommand::new(config.as_deref())?;
    let assistants = Assistant::value_variants().iter();
    let assistants = assistants.filter(|assistant| !wanted.skip.contains(assistant));
    let connections: Vec<_> = assistants
        .map(|assistant| assistant.connect(&server))
        .collect();

    let mut parts = vec![
        connections.join("\n"),
        format!(
            "Another assistant needs this in its MCP settings:\n{}",
            server.settings()
        ),
    ];
    for workspace in configuration.workspaces.values() {
        let exports = workspace.folders.outbox.display();
        parts.push(format!("Exported files appear in {exports}"));
    }
    parts.extend(open_folders::warnings(&configuration).map_err(describe)?);
    parts.push(FIRST_REQUEST.to_owned());
    writeln!(io::stdout(), "{}", parts.join("\n\n")).map_err(describe)
}
