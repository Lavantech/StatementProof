use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::find_folder;
use crate::outbox_folder::OutboxFolder;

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
    statements: BTreeSet<PathBuf>,
    outbox: OutboxFolder,
    state: PathBuf,
    taken: Vec<PathBuf>,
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
        let mut workspaces = declared
            .iter()
            .map(|(name, declared)| Ok((name.clone(), Workspace::open(declared, &mut folders)?)))
            .collect::<Result<BTreeMap<_, _>, WorkspaceProblem>>()?;
        for workspace in workspaces.values_mut() {
            let all = folders.claimed.iter().map(|(real_path, _)| real_path);
            let others = all.filter(|folder| !workspace.statements.contains(*folder));
            workspace.taken = others.cloned().collect();
        }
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
        let statements = declared.statements.iter();
        let statements = statements.map(|folder| folders.claim(folder));
        Ok(Self {
            statements: statements.collect::<Result<_, _>>()?,
            outbox: OutboxFolder::open(&folders.claim(&declared.outbox)?)
                .map_err(|_| WorkspaceProblem::FolderUnavailable(declared.outbox.clone()))?,
            state: folders.claim(&declared.state)?,
            taken: Vec::new(),
        })
    }

    #[must_use]
    pub fn statements(&self) -> &BTreeSet<PathBuf> {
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

    #[must_use]
    pub fn may_use(&self, real_path: &Path) -> bool {
        !self.taken.iter().any(|taken| overlap(taken, real_path))
    }
}

impl<'a> ClaimedFolders<'a> {
    fn claim(&mut self, folder: &'a Path) -> Result<PathBuf, WorkspaceProblem> {
        let real_path = find_folder(folder)
            .map_err(|_| WorkspaceProblem::FolderUnavailable(folder.to_path_buf()))?;
        let mut claimed = self.claimed.iter();
        if let Some((_, other)) = claimed.find(|(other, _)| overlap(other, &real_path)) {
            return Err(WorkspaceProblem::FoldersOverlap(
                other.to_path_buf(),
                folder.to_path_buf(),
            ));
        }
        self.claimed.push((real_path.clone(), folder));
        Ok(real_path)
    }
}

#[must_use]
pub fn overlap(one: &Path, other: &Path) -> bool {
    one.starts_with(other) || other.starts_with(one)
}
