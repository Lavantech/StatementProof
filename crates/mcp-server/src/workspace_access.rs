use std::path::Path;

use statementproof_local_workspace::LocalWorkspace;
use tokio::task::spawn_blocking;

use crate::tool_problem::ToolProblem;

#[derive(Clone)]
pub(crate) struct WorkspaceAccess(LocalWorkspace);

impl WorkspaceAccess {
    pub(crate) fn new(workspace: LocalWorkspace) -> Self {
        Self(workspace)
    }

    pub(crate) async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<T, ToolProblem> {
        let workspace = self.0.clone();
        spawn_blocking(move || work(&workspace))
            .await
            .map_err(|_| ToolProblem::Internal)?
    }

    pub(crate) async fn within<T: Send + 'static>(
        &self,
        folder: Option<String>,
        work: impl FnOnce(&LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<T, ToolProblem> {
        self.run(move |workspace| {
            let folder = folder.as_deref().map(Path::new);
            work(&workspace.within(folder)?)
        })
        .await
    }
}
