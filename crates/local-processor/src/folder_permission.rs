use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use statementproof_application::StoreProblem;
use statementproof_statement_files::{UnusableFolder, find_folder, overlap};

use crate::{LocalProcessor, LocalWorkspace};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WantedFolder {
    pub real_path: PathBuf,
    pub is_permitted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderProblem {
    NonePermitted,
    NotPermitted,
    InTheWay,
    Unusable(UnusableFolder),
    Store(StoreProblem),
}

impl LocalWorkspace {
    pub fn within(&self, folder: Option<&Path>) -> Result<Self, FolderProblem> {
        let permitted = self.permitted_folders()?;
        let Some(folder) = folder else {
            let is_any_permitted = !permitted.is_empty();
            return is_any_permitted
                .then(|| self.clone())
                .ok_or(FolderProblem::NonePermitted);
        };
        let real_path = find_folder(folder)?;
        is_inside(&real_path, &permitted)
            .then(|| self.limited_to(real_path))
            .ok_or(FolderProblem::NotPermitted)
    }
}

impl LocalProcessor {
    pub fn find_folder(
        &self,
        workspace: &str,
        folder: &Path,
    ) -> Result<WantedFolder, FolderProblem> {
        let real_path = find_folder(folder)?;
        let mut is_permitted = false;
        for (name, other) in self.workspaces() {
            let permitted = other.permitted_folders()?;
            if name == workspace {
                is_permitted = is_inside(&real_path, &permitted);
                if !other.may_use(&real_path) {
                    return Err(FolderProblem::InTheWay);
                }
            } else if permitted.iter().any(|folder| overlap(folder, &real_path)) {
                return Err(FolderProblem::InTheWay);
            }
        }
        Ok(WantedFolder {
            real_path,
            is_permitted,
        })
    }
}

impl From<UnusableFolder> for FolderProblem {
    fn from(problem: UnusableFolder) -> Self {
        Self::Unusable(problem)
    }
}

impl From<StoreProblem> for FolderProblem {
    fn from(problem: StoreProblem) -> Self {
        Self::Store(problem)
    }
}

fn is_inside(real_path: &Path, folders: &BTreeSet<PathBuf>) -> bool {
    real_path
        .ancestors()
        .any(|ancestor| folders.contains(ancestor))
}
