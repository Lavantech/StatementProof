use std::sync::Arc;

use statementproof_local_processor::{LocalProcessor, LocalWorkspace};
use tokio::task::spawn_blocking;

use crate::tool_problem::ToolProblem;

#[derive(Clone)]
pub(crate) struct WorkspaceAccess(Arc<LocalProcessor>);

impl WorkspaceAccess {
    pub(crate) fn new(processor: Arc<LocalProcessor>) -> Self {
        Self(processor)
    }

    pub(crate) async fn all<T: Send + 'static>(
        &self,
        work: impl Fn(String, &LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<Vec<T>, ToolProblem> {
        let processor = Arc::clone(&self.0);
        run_blocking(move || {
            let workspaces = processor.workspaces().iter();
            workspaces
                .map(|(name, workspace)| work(name.clone(), workspace))
                .collect()
        })
        .await
    }

    pub(crate) async fn one<T: Send + 'static>(
        &self,
        name: Option<String>,
        work: impl FnOnce(String, &LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<T, ToolProblem> {
        let processor = Arc::clone(&self.0);
        run_blocking(move || {
            let workspaces = processor.workspaces();
            let (name, workspace) = match name {
                Some(name) => workspaces
                    .get_key_value(&name)
                    .ok_or(ToolProblem::UnknownWorkspace)?,
                None => workspaces
                    .first_key_value()
                    .filter(|_| workspaces.len() == 1)
                    .ok_or(ToolProblem::WorkspaceRequired)?,
            };
            work(name.clone(), workspace)
        })
        .await
    }
}

async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ToolProblem> + Send + 'static,
) -> Result<T, ToolProblem> {
    spawn_blocking(work)
        .await
        .map_err(|_| ToolProblem::Internal)?
}
