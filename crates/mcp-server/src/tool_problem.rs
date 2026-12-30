use rmcp::ErrorData;
use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::model::{CallToolResponse, CallToolResult};
use serde_json::json;
use statementproof_application::StoreProblem;
use statementproof_local_processor::{JobFailure, ProcessingProblem};
use strum::IntoStaticStr;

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
    Cancelled,
    Internal,
}

impl From<ProcessingProblem> for ToolProblem {
    fn from(problem: ProcessingProblem) -> Self {
        match problem {
            ProcessingProblem::TooManyFiles => Self::TooManyFiles,
            ProcessingProblem::Store(problem) => problem.into(),
        }
    }
}

impl From<JobFailure> for ToolProblem {
    fn from(failure: JobFailure) -> Self {
        match failure {
            JobFailure::Store(problem) => problem.into(),
            JobFailure::Internal => Self::Internal,
        }
    }
}

impl From<StoreProblem> for ToolProblem {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::Unavailable => Self::StateUnavailable,
            StoreProblem::Damaged => Self::StateDamaged,
            StoreProblem::ChangedMeanwhile => Self::StateChangedMeanwhile,
        }
    }
}

impl IntoCallToolResult for ToolProblem {
    fn into_call_tool_result(self) -> Result<CallToolResponse, ErrorData> {
        let code: &'static str = self.into();
        Ok(CallToolResult::structured_error(json!({ "error": code })).into())
    }
}
