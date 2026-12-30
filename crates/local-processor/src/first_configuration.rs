use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::ConfigurationProblem;

const GUIDE: &str =
    "https://github.com/Lavantech/StatementProof/blob/main/docs/mcp/README.md#settings";

#[derive(Debug, Clone, Copy)]
pub struct FirstWorkspace<'a> {
    pub name: &'a str,
    pub statements: &'a Path,
    pub outbox: &'a Path,
    pub state: &'a Path,
}

#[derive(Serialize)]
struct Configuration<'a> {
    workspaces: BTreeMap<&'a str, Folders<'a>>,
}

#[derive(Serialize)]
struct Folders<'a> {
    statements: [&'a Path; 1],
    outbox: &'a Path,
    state: &'a Path,
}

pub fn first_configuration(workspace: FirstWorkspace<'_>) -> Result<String, ConfigurationProblem> {
    let folders = Folders {
        statements: [workspace.statements],
        outbox: workspace.outbox,
        state: workspace.state,
    };
    let configuration = Configuration {
        workspaces: BTreeMap::from([(workspace.name, folders)]),
    };
    let text = toml::to_string(&configuration)
        .map_err(|error| ConfigurationProblem::Invalid(error.to_string()))?;
    Ok(format!("# Every setting is explained at {GUIDE}\n\n{text}"))
}
