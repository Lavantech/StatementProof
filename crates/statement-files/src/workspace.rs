use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::find_folder;
use crate::outbox_folder::OutboxFolder;

#[derive(Debug)]
pub struct Workspace {
    statements: BTreeSet<PathBuf>,
    outbox: OutboxFolder,
    state: PathBuf,
    own_folders: [PathBuf; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceProblem {
    FolderUnavailable(PathBuf),
    FoldersOverlap(PathBuf, PathBuf),
}

impl Workspace {
    pub fn open(
        statements: &[PathBuf],
        outbox: &Path,
        state: &Path,
    ) -> Result<Self, WorkspaceProblem> {
        let own_folders = [find(outbox)?, find(state)?];
        let [real_outbox, real_state] = &own_folders;
        if overlap(real_outbox, real_state) {
            return Err(overlapping(outbox, state));
        }
        let mut real_statements = BTreeSet::new();
        for folder in statements {
            let real_path = find(folder)?;
            for (own, declared) in own_folders.iter().zip([outbox, state]) {
                if overlap(own, &real_path) {
                    return Err(overlapping(folder, declared));
                }
            }
            real_statements.insert(real_path);
        }
        Ok(Self {
            statements: real_statements,
            outbox: OutboxFolder::open(real_outbox).map_err(|_| unavailable(outbox))?,
            state: real_state.clone(),
            own_folders,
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
    pub fn may_read(&self, real_path: &Path) -> bool {
        !self.own_folders.iter().any(|own| overlap(own, real_path))
    }
}

fn find(folder: &Path) -> Result<PathBuf, WorkspaceProblem> {
    find_folder(folder).map_err(|_| unavailable(folder))
}

fn unavailable(folder: &Path) -> WorkspaceProblem {
    WorkspaceProblem::FolderUnavailable(folder.to_path_buf())
}

fn overlapping(one: &Path, other: &Path) -> WorkspaceProblem {
    WorkspaceProblem::FoldersOverlap(one.to_path_buf(), other.to_path_buf())
}

fn overlap(one: &Path, other: &Path) -> bool {
    one.starts_with(other) || other.starts_with(one)
}
