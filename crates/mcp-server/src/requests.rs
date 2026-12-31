use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Deserialize;
use statementproof_application::{ExportFormat, ExportScope};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListRequest {}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct FolderRequest {
    #[schemars(
        description = "The full path of the folder that the user named, such as \
            /home/ana/statements or ~/statements."
    )]
    pub(crate) folder: String,
    #[serde(default)]
    #[schemars(
        description = "true only after you asked the user the question of the last result in the \
            conversation and the user said yes."
    )]
    pub(crate) user_agreed: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportFolderRequest {
    #[schemars(
        description = "The full path of the folder that the user named for the files, such as \
            /home/ana/budget or ~/budget. It may be a new one. Leave it out when the user named \
            none, and the user chooses one."
    )]
    pub(crate) folder: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "true only after you asked the user the question of the last result in the \
            conversation and the user agreed or named the folder."
    )]
    pub(crate) user_agreed: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportRequest {
    #[schemars(
        description = "The folder of the statements, when the user named one. Its full path, such \
            as /home/ana/statements or ~/statements. Every permitted folder when left out."
    )]
    pub(crate) folder: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "new_and_corrected leaves out everything exported before, also into another \
            folder. everything writes all of it again."
    )]
    pub(crate) scope: Scope,
    #[serde(default)]
    #[schemars(
        description = "The kinds of files to write, when the user named any. The ones from the \
            configuration when left out."
    )]
    pub(crate) formats: BTreeSet<Format>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AnswerRequest {
    #[schemars(description = "The same folder as in the call of export_statements that asked.")]
    pub(crate) folder: Option<String>,
    #[schemars(description = "The question_id of the questions the user answered.")]
    pub(crate) question_id: String,
    #[schemars(
        description = "What the user answered, by the name under ask_for. Leave out what the user \
            did not say. Never guess."
    )]
    pub(crate) answers: BTreeMap<String, String>,
    #[serde(default)]
    #[schemars(description = "The same formats as in the call of export_statements that asked.")]
    pub(crate) formats: BTreeSet<Format>,
}

#[derive(Debug, Default, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Scope {
    #[default]
    NewAndCorrected,
    Everything,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Format {
    Ofx,
    Csv,
    Xlsx,
}

impl From<Format> for ExportFormat {
    fn from(format: Format) -> Self {
        match format {
            Format::Ofx => Self::Ofx,
            Format::Csv => Self::Csv,
            Format::Xlsx => Self::Xlsx,
        }
    }
}

impl From<Scope> for ExportScope {
    fn from(scope: Scope) -> Self {
        match scope {
            Scope::NewAndCorrected => Self::NewAndCorrected,
            Scope::Everything => Self::Everything,
        }
    }
}
