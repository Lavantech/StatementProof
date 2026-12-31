use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use statementproof_application::StoreProblem;
use statementproof_statement_files::{UnusableFolder, find_folder};

use crate::LocalWorkspace;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WantedFolder {
    pub real_path: PathBuf,
    pub is_permitted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderProblem {
    NonePermitted,
    NotPermitted,
    NoneForExports,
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

    pub fn find_folder(&self, folder: &Path) -> Result<WantedFolder, FolderProblem> {
        let real_path = find_folder(folder)?;
        if !self.may_use(&real_path) {
            return Err(FolderProblem::InTheWay);
        }
        Ok(WantedFolder {
            is_permitted: is_inside(&real_path, &self.permitted_folders()?),
            real_path,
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
