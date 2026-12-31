use rmcp::ErrorData;
use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::model::{CallToolResponse, CallToolResult};
use serde_json::json;
use statementproof_application::StoreProblem;
use statementproof_local_workspace::{FolderProblem, ProcessingProblem, UnusableFolder};
use strum::IntoStaticStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum ToolProblem {
    FolderRequired,
    FolderNotPermitted,
    FolderNotFound,
    FolderNotReadable,
    FolderNotWritable,
    FolderInTheWay,
    FullPathRequired,
    ExportFolderRequired,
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

impl From<FolderProblem> for ToolProblem {
    fn from(problem: FolderProblem) -> Self {
        match problem {
            FolderProblem::NonePermitted => Self::FolderRequired,
            FolderProblem::NotPermitted => Self::FolderNotPermitted,
            FolderProblem::NoneForExports => Self::ExportFolderRequired,
            FolderProblem::InTheWay => Self::FolderInTheWay,
            FolderProblem::Unusable(UnusableFolder::NotAFullPath) => Self::FullPathRequired,
            FolderProblem::Unusable(UnusableFolder::NotFound) => Self::FolderNotFound,
            FolderProblem::Unusable(UnusableFolder::Unreadable) => Self::FolderNotReadable,
            FolderProblem::Unusable(UnusableFolder::Unwritable) => Self::FolderNotWritable,
            FolderProblem::Store(problem) => problem.into(),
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
