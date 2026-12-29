use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use syncengine_application::MissingPostingDates;
use syncengine_statement_files::DeclaredFolders;
use syncengine_workspace_store::Retention;

const LONGEST_NAME: usize = 64;

#[derive(Debug, Clone)]
pub struct Configuration {
    pub workspaces: BTreeMap<String, WorkspaceSettings>,
}

#[derive(Debug, Clone)]
pub struct WorkspaceSettings {
    pub folders: DeclaredFolders,
    pub retention: Retention,
    pub missing_posting_dates: MissingPostingDates,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigurationProblem {
    Unreadable,
    Invalid(String),
    NoWorkspace,
    WorkspaceName(String),
    RelativeFolder(PathBuf),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenConfiguration {
    workspaces: BTreeMap<String, WrittenWorkspace>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenWorkspace {
    statements: Vec<PathBuf>,
    outbox: PathBuf,
    state: PathBuf,
    #[serde(default)]
    retention: WrittenRetention,
    #[serde(default)]
    missing_posting_dates: WrittenPostingDates,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum WrittenRetention {
    #[default]
    Persistent,
    Hybrid {
        days_after_export: u16,
    },
    Stateless,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum WrittenPostingDates {
    #[default]
    BlockExport,
    UseTransactionDates,
}

impl Configuration {
    pub fn read(path: &Path) -> Result<Self, ConfigurationProblem> {
        let text = fs::read_to_string(path).map_err(|_| ConfigurationProblem::Unreadable)?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, ConfigurationProblem> {
        let written: WrittenConfiguration = toml::from_str(text)
            .map_err(|error| ConfigurationProblem::Invalid(error.to_string()))?;
        if written.workspaces.is_empty() {
            return Err(ConfigurationProblem::NoWorkspace);
        }
        let workspaces = written
            .workspaces
            .into_iter()
            .map(|(name, workspace)| {
                if !is_plain_name(&name) {
                    return Err(ConfigurationProblem::WorkspaceName(name));
                }
                Ok((name, workspace.try_into()?))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { workspaces })
    }
}

impl TryFrom<WrittenWorkspace> for WorkspaceSettings {
    type Error = ConfigurationProblem;

    fn try_from(written: WrittenWorkspace) -> Result<Self, ConfigurationProblem> {
        let folders = DeclaredFolders {
            statements: written.statements,
            outbox: written.outbox,
            state: written.state,
        };
        let relative = folders
            .statements
            .iter()
            .chain([&folders.outbox, &folders.state])
            .find(|folder| folder.is_relative());
        if let Some(folder) = relative {
            return Err(ConfigurationProblem::RelativeFolder(folder.clone()));
        }
        Ok(Self {
            folders,
            retention: match written.retention {
                WrittenRetention::Persistent => Retention::Persistent,
                WrittenRetention::Hybrid { days_after_export } => {
                    Retention::Hybrid { days_after_export }
                }
                WrittenRetention::Stateless => Retention::Stateless,
            },
            missing_posting_dates: match written.missing_posting_dates {
                WrittenPostingDates::BlockExport => MissingPostingDates::BlockExport,
                WrittenPostingDates::UseTransactionDates => {
                    MissingPostingDates::UseTransactionDates
                }
            },
        })
    }
}

fn is_plain_name(name: &str) -> bool {
    let is_plain =
        |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte);
    !name.is_empty() && name.len() <= LONGEST_NAME && name.bytes().all(is_plain)
}

impl fmt::Display for ConfigurationProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => formatter.write_str("the configuration file cannot be read"),
            Self::Invalid(reason) => write!(formatter, "the configuration is not valid: {reason}"),
            Self::NoWorkspace => formatter.write_str("the configuration names no workspace"),
            Self::WorkspaceName(name) => write!(
                formatter,
                "the workspace name {name:?} may only use a to z, 0 to 9, - and _, \
                and at most {LONGEST_NAME} characters"
            ),
            Self::RelativeFolder(folder) => write!(
                formatter,
                "write the full path of the folder {}",
                folder.display()
            ),
        }
    }
}
