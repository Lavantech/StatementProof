mod claude_code;
mod claude_desktop;
mod codex;
mod settings_file;

use std::path::Path;
use std::process::{Command, Output};

use clap::ValueEnum;

use crate::settings::describe;

use crate::server_command::ServerCommand;

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Assistant {
    ClaudeCode,
    ClaudeDesktop,
    Codex,
}

pub(crate) struct ModelToMeasure<'a> {
    pub(crate) name: &'a str,
    pub(crate) effort: Option<&'a str>,
}

const TASK: &str = "Export all my statements with StatementProof. I cannot answer questions now, \
    so stop when nothing but questions for me is left.";

enum Connection {
    Connected,
    NotInstalled,
}

impl Assistant {
    pub(crate) fn connect(self, server: &ServerCommand) -> String {
        let connection = match self {
            Self::ClaudeCode => claude_code::connect(server),
            Self::ClaudeDesktop => claude_desktop::connect(server),
            Self::Codex => codex::connect(server),
        };
        let name = self.name();
        match connection {
            Ok(Connection::Connected) => format!("Connected {name}."),
            Ok(Connection::NotInstalled) => format!("Did not find {name}."),
            Err(problem) => format!("Did not change {name}: {problem}"),
        }
    }

    pub(crate) fn let_it_read(
        self,
        model: &ModelToMeasure<'_>,
        server: &ServerCommand,
        folder: &Path,
    ) -> Result<(), String> {
        match self {
            Self::ClaudeCode => claude_code::let_it_read(model, server, folder),
            Self::Codex => codex::let_it_read(model, server, folder),
            Self::ClaudeDesktop => Err("Claude Desktop cannot read without a person".to_owned()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::ClaudeDesktop => "Claude Desktop",
            Self::Codex => "Codex and the ChatGPT desktop app",
        }
    }
}

fn finish(command: &mut Command, name: &str) -> Result<(), String> {
    let output = command.output().map_err(describe)?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!("{name} stopped: {}", last_words(&output)))
}

fn last_words(output: &Output) -> String {
    let written = if output.stderr.is_empty() {
        &output.stdout
    } else {
        &output.stderr
    };
    String::from_utf8_lossy(written).trim().to_owned()
}
