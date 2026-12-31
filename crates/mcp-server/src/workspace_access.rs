use std::path::{Path, PathBuf};
use std::sync::Arc;

use statementproof_local_processor::{LocalProcessor, LocalWorkspace, WantedFolder};
use tokio::task::spawn_blocking;

use crate::tool_problem::ToolProblem;

#[derive(Clone)]
pub(crate) struct WorkspaceAccess(Arc<LocalProcessor>);

pub(crate) struct Place {
    pub(crate) workspace: Option<String>,
    pub(crate) folder: Option<String>,
}

impl WorkspaceAccess {
    pub(crate) fn new(processor: Arc<LocalProcessor>) -> Self {
        Self(processor)
    }

    pub(crate) async fn all<T: Send + 'static>(
        &self,
        work: impl Fn(String, &LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<Vec<T>, ToolProblem> {
        self.run(move |processor| {
            let workspaces = processor.workspaces().iter();
            workspaces
                .map(|(name, workspace)| work(name.clone(), workspace))
                .collect()
        })
        .await
    }

    async fn one<T: Send + 'static>(
        &self,
        name: Option<String>,
        work: impl FnOnce(String, &LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<T, ToolProblem> {
        self.run(move |processor| {
            let (name, workspace) = find(processor, name)?;
            work(name.clone(), workspace)
        })
        .await
    }

    pub(crate) async fn within<T: Send + 'static>(
        &self,
        place: Place,
        work: impl FnOnce(String, &LocalWorkspace) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<T, ToolProblem> {
        self.one(place.workspace, move |name, workspace| {
            let folder = place.folder.as_deref().map(Path::new);
            work(name, &workspace.within(folder)?)
        })
        .await
    }

    pub(crate) async fn find_folder(
        &self,
        workspace: Option<String>,
        folder: String,
    ) -> Result<(String, WantedFolder), ToolProblem> {
        self.run(move |processor| {
            let (name, _) = find(processor, workspace)?;
            let folder = processor.find_folder(name, Path::new(&folder))?;
            Ok((name.clone(), folder))
        })
        .await
    }

    pub(crate) async fn permit(
        &self,
        workspace: String,
        real_path: PathBuf,
    ) -> Result<(), ToolProblem> {
        self.one(Some(workspace), move |_, workspace| {
            Ok(workspace.permit(&real_path)?)
        })
        .await
    }

    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&LocalProcessor) -> Result<T, ToolProblem> + Send + 'static,
    ) -> Result<T, ToolProblem> {
        let processor = Arc::clone(&self.0);
        spawn_blocking(move || work(&processor))
            .await
            .map_err(|_| ToolProblem::Internal)?
    }
}

fn find(
    processor: &LocalProcessor,
    name: Option<String>,
) -> Result<(&String, &LocalWorkspace), ToolProblem> {
    let workspaces = processor.workspaces();
    match name {
        Some(name) => workspaces
            .get_key_value(&name)
            .ok_or(ToolProblem::UnknownWorkspace),
        None => workspaces
            .first_key_value()
            .filter(|_| workspaces.len() == 1)
            .ok_or(ToolProblem::WorkspaceRequired),
    }
}
