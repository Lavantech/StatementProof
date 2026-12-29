use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::outbox_folder::OutboxFolder;
use crate::workspace_folders::WorkspaceFolders;

#[derive(Debug, Clone)]
pub struct DeclaredFolders {
    pub statements: Vec<PathBuf>,
    pub outbox: PathBuf,
    pub state: PathBuf,
}

#[derive(Debug)]
pub struct Workspaces {
    workspaces: BTreeMap<String, Workspace>,
}

#[derive(Debug)]
pub struct Workspace {
    statements: WorkspaceFolders,
    outbox: OutboxFolder,
    state: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceProblem {
    FolderUnavailable(PathBuf),
    FoldersOverlap(PathBuf, PathBuf),
}

#[derive(Default)]
struct ClaimedFolders<'a> {
    claimed: Vec<(PathBuf, &'a Path)>,
}

impl Workspaces {
    pub fn open(declared: &BTreeMap<String, DeclaredFolders>) -> Result<Self, WorkspaceProblem> {
        let mut folders = ClaimedFolders::default();
        let workspaces = declared
            .iter()
            .map(|(name, declared)| Ok((name.clone(), Workspace::open(declared, &mut folders)?)))
            .collect::<Result<_, WorkspaceProblem>>()?;
        Ok(Self { workspaces })
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Workspace> {
        self.workspaces.get(name)
    }

    #[must_use]
    pub fn into_workspaces(self) -> BTreeMap<String, Workspace> {
        self.workspaces
    }
}

impl Workspace {
    fn open<'a>(
        declared: &'a DeclaredFolders,
        folders: &mut ClaimedFolders<'a>,
    ) -> Result<Self, WorkspaceProblem> {
        let mut statements = WorkspaceFolders::default();
        for folder in &declared.statements {
            let real_path = folders.claim(folder)?;
            statements
                .authorize(folder, &real_path)
                .map_err(|_| WorkspaceProblem::FolderUnavailable(folder.clone()))?;
        }
        let outbox = OutboxFolder::open(&folders.claim(&declared.outbox)?)
            .map_err(|_| WorkspaceProblem::FolderUnavailable(declared.outbox.clone()))?;
        let state = folders.claim(&declared.state)?;
        Ok(Self {
            statements,
            outbox,
            state,
        })
    }

    #[must_use]
    pub fn statements(&self) -> &WorkspaceFolders {
        &self.statements
    }

    #[must_use]
    pub fn outbox(&self) -> &OutboxFolder {
        &self.outbox
    }

    #[must_use]
    pub fn state(&self) -> &Path {
        &self.state
    }
}

impl<'a> ClaimedFolders<'a> {
    fn claim(&mut self, folder: &'a Path) -> Result<PathBuf, WorkspaceProblem> {
        let real_path = fs::canonicalize(folder)
            .ok()
            .filter(|path| path.is_dir())
            .ok_or_else(|| WorkspaceProblem::FolderUnavailable(folder.to_path_buf()))?;
        let overlapping = self
            .claimed
            .iter()
            .find(|(other, _)| other.starts_with(&real_path) || real_path.starts_with(other));
        if let Some((_, other)) = overlapping {
            return Err(WorkspaceProblem::FoldersOverlap(
                other.to_path_buf(),
                folder.to_path_buf(),
            ));
        }
        self.claimed.push((real_path.clone(), folder));
        Ok(real_path)
    }
}
