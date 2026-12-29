use rmcp::ErrorData;
use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::model::{CallToolResponse, CallToolResult};
use serde_json::json;
use strum::IntoStaticStr;
use syncengine_application::StoreProblem;
use syncengine_local_processor::ProcessingProblem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum ToolProblem {
    WorkspaceRequired,
    UnknownWorkspace,
    UnknownJob,
    NoJobYet,
    TooManyFiles,
    StateUnavailable,
    StateDamaged,
    StateChangedMeanwhile,
    Internal,
}

impl From<ProcessingProblem> for ToolProblem {
    fn from(problem: ProcessingProblem) -> Self {
        match problem {
            ProcessingProblem::TooManyFiles => Self::TooManyFiles,
            ProcessingProblem::Store(StoreProblem::Unavailable) => Self::StateUnavailable,
            ProcessingProblem::Store(StoreProblem::Damaged) => Self::StateDamaged,
            ProcessingProblem::Store(StoreProblem::ChangedMeanwhile) => Self::StateChangedMeanwhile,
        }
    }
}

impl IntoCallToolResult for ToolProblem {
    fn into_call_tool_result(self) -> Result<CallToolResponse, ErrorData> {
        let code: &'static str = self.into();
        Ok(CallToolResult::structured_error(json!({ "error": code })).into())
    }
}
