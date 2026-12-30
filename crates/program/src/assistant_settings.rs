use std::env::current_exe;
use std::fs::canonicalize;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;
use which::{which, which_all};

use crate::settings::describe;

const SERVER_NAME: &str = "statementproof";
const CLAUDE_CODE: &str = "claude";

pub(crate) struct ServerCommand {
    program: String,
    arguments: Vec<String>,
}

pub(crate) enum ClaudeCode {
    Connected,
    NotInstalled,
    NotChanged(String),
}

impl ServerCommand {
    pub(crate) fn new(config: Option<&Path>) -> Result<Self, String> {
        let mut arguments = vec!["mcp".to_owned()];
        if let Some(config) = config {
            arguments.extend(["--config".to_owned(), text_of(config)?]);
        }
        Ok(Self {
            program: text_of(&this_program()?)?,
            arguments,
        })
    }

    pub(crate) fn settings(&self) -> String {
        let settings = json!({
            "mcpServers": {
                SERVER_NAME: { "command": self.program, "args": self.arguments },
            },
        });
        format!("{settings:#}")
    }

    pub(crate) fn connect_claude_code(&self) -> ClaudeCode {
        let Ok(claude) = which(CLAUDE_CODE) else {
            return ClaudeCode::NotInstalled;
        };
        let added = Command::new(claude)
            .args(["mcp", "add", "--scope", "user", SERVER_NAME, "--"])
            .arg(&self.program)
            .args(&self.arguments)
            .output();
        match added {
            Ok(output) if output.status.success() => ClaudeCode::Connected,
            Ok(output) => {
                let reason = String::from_utf8_lossy(&output.stderr);
                ClaudeCode::NotChanged(reason.trim().to_owned())
            }
            Err(error) => ClaudeCode::NotChanged(error.to_string()),
        }
    }
}

fn this_program() -> Result<PathBuf, String> {
    let running = current_exe().map_err(describe)?;
    let real_path = canonicalize(&running).map_err(describe)?;
    let on_the_path = which_all(SERVER_NAME)
        .into_iter()
        .flatten()
        .find(|found| canonicalize(found).is_ok_and(|found| found == real_path));
    Ok(on_the_path.unwrap_or(running))
}

fn text_of(path: &Path) -> Result<String, String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("the path {} is not valid text", path.display()))
}
