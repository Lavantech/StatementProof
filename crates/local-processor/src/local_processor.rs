use std::collections::BTreeMap;
use std::fmt;

use statementproof_statement_files::{DeclaredFolders, WorkspaceProblem, Workspaces};
use statementproof_workspace_store::{OpenProblem, WorkspaceStore};

use crate::shared_store::SharedStore;
use crate::workspace_ai::WorkspaceAi;
use crate::{AiSetupProblem, Configuration, LocalWorkspace};

#[derive(Debug)]
pub struct LocalProcessor {
    workspaces: BTreeMap<String, LocalWorkspace>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupProblem {
    Folders(WorkspaceProblem),
    State {
        workspace: String,
        problem: OpenProblem,
    },
    Ai(AiSetupProblem),
}

impl LocalProcessor {
    pub fn open(configuration: &Configuration) -> Result<Self, SetupProblem> {
        let declared: BTreeMap<String, DeclaredFolders> = configuration
            .workspaces
            .iter()
            .map(|(name, settings)| (name.clone(), settings.folders.clone()))
            .collect();
        let folders = Workspaces::open(&declared).map_err(SetupProblem::Folders)?;
        let workspaces = folders
            .into_workspaces()
            .into_iter()
            .zip(configuration.workspaces.values())
            .map(|((name, folders), settings)| {
                let store = WorkspaceStore::open(folders.state(), settings.retention).map_err(
                    |problem| SetupProblem::State {
                        workspace: name.clone(),
                        problem,
                    },
                )?;
                let ai = settings
                    .ai
                    .as_ref()
                    .map(WorkspaceAi::open)
                    .transpose()
                    .map_err(SetupProblem::Ai)?;
                let workspace = LocalWorkspace::new(
                    folders,
                    SharedStore::new(store),
                    settings.policy.clone(),
                    ai.unwrap_or_default(),
                );
                Ok((name, workspace))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { workspaces })
    }

    #[must_use]
    pub fn workspaces(&self) -> &BTreeMap<String, LocalWorkspace> {
        &self.workspaces
    }
}

impl fmt::Display for SetupProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Folders(WorkspaceProblem::FolderUnavailable(folder)) => {
                write!(formatter, "cannot open the folder {}", folder.display())
            }
            Self::Folders(WorkspaceProblem::FoldersOverlap(one, other)) => write!(
                formatter,
                "the folders {} and {} overlap",
                one.display(),
                other.display()
            ),
            Self::Ai(problem) => problem.fmt(formatter),
            Self::State { workspace, problem } => {
                let reason = match problem {
                    OpenProblem::Unavailable => "cannot be opened",
                    OpenProblem::FromANewerVersion => {
                        "comes from a newer version of StatementProof"
                    }
                    OpenProblem::Damaged => "is damaged",
                };
                write!(
                    formatter,
                    "the database of the workspace {workspace} {reason}"
                )
            }
        }
    }
}
