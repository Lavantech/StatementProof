use std::env::current_exe;
use std::fs::canonicalize;
use std::path::{Path, PathBuf};

use serde_json::json;
use which::which_all;

use crate::settings::describe;

pub(crate) const SERVER_NAME: &str = "statementproof";

pub(crate) struct ServerCommand {
    pub(crate) program: String,
    pub(crate) arguments: Vec<String>,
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

pub(crate) fn text_of(path: &Path) -> Result<String, String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("the path {} is not valid text", path.display()))
}
