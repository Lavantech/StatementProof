use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::ConfigurationProblem;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct SingleWorkspace<'a> {
    pub statements: &'a [&'a Path],
    pub outbox: &'a Path,
    pub state: &'a Path,
}

#[derive(Serialize)]
struct WrittenConfiguration<'a> {
    workspaces: BTreeMap<&'a str, SingleWorkspace<'a>>,
}

impl SingleWorkspace<'_> {
    pub fn write_configuration(&self, name: &str) -> Result<String, ConfigurationProblem> {
        let configuration = WrittenConfiguration {
            workspaces: BTreeMap::from([(name, *self)]),
        };
        toml::to_string(&configuration)
            .map_err(|error| ConfigurationProblem::Invalid(error.to_string()))
    }
}
