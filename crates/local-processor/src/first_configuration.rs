use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::ConfigurationProblem;

const GUIDE: &str = "https://github.com/Lavantech/StatementProof/blob/main/docs/settings/README.md";

#[derive(Debug, Clone, Copy)]
pub struct FirstWorkspace<'a> {
    pub name: &'a str,
    pub statements: &'a Path,
    pub outbox: &'a Path,
    pub state: &'a Path,
}

#[derive(Serialize)]
struct Configuration<'a> {
    workspaces: BTreeMap<&'a str, Workspace<'a>>,
}

#[derive(Serialize)]
struct Workspace<'a> {
    statements: [&'a Path; 1],
    outbox: &'a Path,
    state: &'a Path,
}

pub fn first_configuration(first: FirstWorkspace<'_>) -> Result<String, ConfigurationProblem> {
    let workspace = Workspace {
        statements: [first.statements],
        outbox: first.outbox,
        state: first.state,
    };
    let configuration = Configuration {
        workspaces: BTreeMap::from([(first.name, workspace)]),
    };
    let text = toml::to_string(&configuration)
        .map_err(|error| ConfigurationProblem::Invalid(error.to_string()))?;
    Ok(format!("# Every setting is explained at {GUIDE}\n\n{text}"))
}
