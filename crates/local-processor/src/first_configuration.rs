use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::{AiChoice, CloudProvider, ConfigurationProblem, ModelSettings};

const GUIDE: &str = "https://github.com/Lavantech/StatementProof/blob/main/docs/settings/README.md";

#[derive(Debug, Clone, Copy)]
pub struct FirstWorkspace<'a> {
    pub name: &'a str,
    pub statements: &'a Path,
    pub outbox: &'a Path,
    pub state: &'a Path,
    pub model: Option<&'a ModelSettings>,
}

#[derive(Serialize)]
struct Configuration<'a> {
    workspaces: BTreeMap<&'a str, Workspace<'a>>,
    ai: Option<Model<'a>>,
}

#[derive(Serialize)]
struct Workspace<'a> {
    statements: [&'a Path; 1],
    outbox: &'a Path,
    state: &'a Path,
    ai: Option<AiChoice>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Model<'a> {
    Local {
        address: &'a str,
        model: &'a str,
    },
    Cloud {
        provider: CloudProvider,
        model: &'a str,
        key_file: &'a Path,
    },
}

pub fn first_configuration(first: FirstWorkspace<'_>) -> Result<String, ConfigurationProblem> {
    let workspace = Workspace {
        statements: [first.statements],
        outbox: first.outbox,
        state: first.state,
        ai: first.model.map(choice_of),
    };
    let configuration = Configuration {
        workspaces: BTreeMap::from([(first.name, workspace)]),
        ai: first.model.map(Model::from),
    };
    let text = toml::to_string(&configuration)
        .map_err(|error| ConfigurationProblem::Invalid(error.to_string()))?;
    Ok(format!("# Every setting is explained at {GUIDE}\n\n{text}"))
}

fn choice_of(model: &ModelSettings) -> AiChoice {
    match model {
        ModelSettings::Local { .. } => AiChoice::Local,
        ModelSettings::Cloud { .. } => AiChoice::Cloud,
    }
}

impl<'a> From<&'a ModelSettings> for Model<'a> {
    fn from(settings: &'a ModelSettings) -> Self {
        match settings {
            ModelSettings::Local { address, name } => Self::Local {
                address,
                model: name,
            },
            ModelSettings::Cloud {
                provider,
                name,
                key_file,
            } => Self::Cloud {
                provider: *provider,
                model: name,
                key_file,
            },
        }
    }
}
