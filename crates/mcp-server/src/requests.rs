use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;
use statementproof_application::ExportScope;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListRequest {}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct WorkspaceRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    pub(crate) workspace: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct JobRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    pub(crate) workspace: Option<String>,
    #[schemars(description = "Job ID from process_statements. The latest job when left out.")]
    pub(crate) job_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    pub(crate) workspace: Option<String>,
    #[serde(default)]
    #[schemars(description = "new_and_corrected leaves out everything exported before.")]
    pub(crate) scope: Scope,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AnswerRequest {
    #[schemars(description = "Workspace name. Needed only when there are several.")]
    pub(crate) workspace: Option<String>,
    #[schemars(description = "The question_id of the questions the user answered.")]
    pub(crate) question_id: String,
    #[schemars(
        description = "What the user answered, by the name under ask_for. Leave out what the user \
            did not say. Never guess."
    )]
    pub(crate) answers: BTreeMap<String, String>,
}

#[derive(Debug, Default, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Scope {
    #[default]
    NewAndCorrected,
    Everything,
}

impl From<Scope> for ExportScope {
    fn from(scope: Scope) -> Self {
        match scope {
            Scope::NewAndCorrected => Self::NewAndCorrected,
            Scope::Everything => Self::Everything,
        }
    }
}
