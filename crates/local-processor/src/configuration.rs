use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use statementproof_application::{ExportFormat, MissingPostingDates};
use statementproof_statement_files::DeclaredFolders;
use statementproof_workspace_store::Retention;

use crate::server_settings::WrittenServer;
use crate::{AiChoice, AiModels, HomeAddress, ModelSettings, ServerSettings};

const LONGEST_NAME: usize = 64;

#[derive(Debug, Clone)]
pub struct Configuration {
    pub workspaces: BTreeMap<String, WorkspaceSettings>,
    pub server: Option<ServerSettings>,
    pub assistant: AssistantSettings,
    pub models: AiModels,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssistantSettings {
    pub may_pass_answers: bool,
}

#[derive(Debug, Clone)]
pub struct WorkspaceSettings {
    pub folders: DeclaredFolders,
    pub retention: Retention,
    pub policy: WorkspacePolicy,
    pub ai: Option<ModelSettings>,
}

#[derive(Debug, Clone)]
pub struct WorkspacePolicy {
    pub missing_posting_dates: MissingPostingDates,
    pub export_formats: BTreeSet<ExportFormat>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigurationProblem {
    Unreadable,
    Invalid(String),
    NoWorkspace,
    WorkspaceName(String),
    RelativePath(PathBuf),
    NoExportFormat(String),
    ServerAddress(String),
    AiNotSet {
        workspace: String,
        table: &'static str,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenConfiguration {
    workspaces: BTreeMap<String, WrittenWorkspace>,
    server: Option<WrittenServer>,
    #[serde(default)]
    assistant: AssistantSettings,
    #[serde(default)]
    ai: AiModels,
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
    #[serde(default = "only_ofx")]
    export_formats: Vec<WrittenFormat>,
    ai: Option<AiChoice>,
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

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum WrittenFormat {
    Ofx,
    Csv,
    Xlsx,
}

fn only_ofx() -> Vec<WrittenFormat> {
    vec![WrittenFormat::Ofx]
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
        if let Some(file) = written.ai.key_file() {
            full_path(file.clone())?;
        }
        let ai = written.ai;
        let workspaces = written
            .workspaces
            .into_iter()
            .map(|(name, workspace)| {
                if !is_plain_name(&name) {
                    return Err(ConfigurationProblem::WorkspaceName(name));
                }
                let settings = workspace.read(&name, &ai)?;
                Ok((name, settings))
            })
            .collect::<Result<_, _>>()?;
        let server = written.server.map(read_server).transpose()?;
        Ok(Self {
            workspaces,
            server,
            assistant: written.assistant,
            models: ai,
        })
    }
}

impl WrittenWorkspace {
    fn read(self, name: &str, ai: &AiModels) -> Result<WorkspaceSettings, ConfigurationProblem> {
        let statements = self.statements.into_iter().map(full_path);
        let folders = DeclaredFolders {
            statements: statements.collect::<Result<_, _>>()?,
            outbox: full_path(self.outbox)?,
            state: full_path(self.state)?,
        };
        if self.export_formats.is_empty() {
            return Err(ConfigurationProblem::NoExportFormat(name.to_owned()));
        }
        let ai = self
            .ai
            .map(|choice| {
                ai.chosen(choice).ok_or(ConfigurationProblem::AiNotSet {
                    workspace: name.to_owned(),
                    table: choice.table(),
                })
            })
            .transpose()?;
        Ok(WorkspaceSettings {
            folders,
            ai,
            retention: match self.retention {
                WrittenRetention::Persistent => Retention::Persistent,
                WrittenRetention::Hybrid { days_after_export } => {
                    Retention::Hybrid { days_after_export }
                }
                WrittenRetention::Stateless => Retention::Stateless,
            },
            policy: WorkspacePolicy {
                missing_posting_dates: match self.missing_posting_dates {
                    WrittenPostingDates::BlockExport => MissingPostingDates::BlockExport,
                    WrittenPostingDates::UseTransactionDates => {
                        MissingPostingDates::UseTransactionDates
                    }
                },
                export_formats: self.export_formats.into_iter().map(Into::into).collect(),
            },
        })
    }
}

impl From<WrittenFormat> for ExportFormat {
    fn from(written: WrittenFormat) -> Self {
        match written {
            WrittenFormat::Ofx => Self::Ofx,
            WrittenFormat::Csv => Self::Csv,
            WrittenFormat::Xlsx => Self::Xlsx,
        }
    }
}

fn read_server(written: WrittenServer) -> Result<ServerSettings, ConfigurationProblem> {
    let address = written.address.map(|address| {
        HomeAddress::parse(&address).ok_or(ConfigurationProblem::ServerAddress(address))
    });
    Ok(ServerSettings {
        listen: written.listen,
        address: address.transpose()?,
        assistant_key_file: full_path(written.assistant_key_file)?,
    })
}

fn full_path(path: PathBuf) -> Result<PathBuf, ConfigurationProblem> {
    if path.is_relative() {
        return Err(ConfigurationProblem::RelativePath(path));
    }
    Ok(path)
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
            Self::RelativePath(path) => {
                write!(formatter, "write the full path of {}", path.display())
            }
            Self::NoExportFormat(workspace) => write!(
                formatter,
                "the workspace {workspace} needs at least one of ofx, csv and xlsx \
                in export_formats"
            ),
            Self::ServerAddress(address) => write!(
                formatter,
                "the address {address:?} under [server] must look like https://nas.example.com"
            ),
            Self::AiNotSet { workspace, table } => write!(
                formatter,
                "the workspace {workspace} uses AI, but the configuration has no {table} table"
            ),
        }
    }
}
