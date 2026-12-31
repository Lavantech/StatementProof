mod claude_code;
mod claude_desktop;
mod codex;
mod settings_file;

use clap::ValueEnum;

pub(crate) use self::claude_code::let_it_read;
use crate::server_command::ServerCommand;

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Assistant {
    ClaudeCode,
    ClaudeDesktop,
    Codex,
}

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

    fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::ClaudeDesktop => "Claude Desktop",
            Self::Codex => "Codex and the ChatGPT desktop app",
        }
    }
}
