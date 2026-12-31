use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::find_folder;
use crate::outbox_folder::OutboxFolder;

#[derive(Debug)]
pub struct Workspace {
    statements: BTreeSet<PathBuf>,
    outbox: Option<OutboxFolder>,
    state: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceProblem {
    FolderUnavailable(PathBuf),
    FoldersOverlap(PathBuf, PathBuf),
}

impl Workspace {
    pub fn open(
        statements: &[PathBuf],
        outbox: Option<&Path>,
        state: &Path,
    ) -> Result<Self, WorkspaceProblem> {
        let real_state = find(state)?;
        let find_apart = |folder: &Path| {
            let real_path = find(folder)?;
            if overlap(&real_path, &real_state) {
                return Err(WorkspaceProblem::FoldersOverlap(
                    folder.to_path_buf(),
                    state.to_path_buf(),
                ));
            }
            Ok(real_path)
        };
        let open_outbox = |outbox: &Path| {
            let real_path = find_apart(outbox)?;
            OutboxFolder::open(&real_path).map_err(|_| unavailable(outbox))
        };
        Ok(Self {
            outbox: outbox.map(open_outbox).transpose()?,
            statements: statements
                .iter()
                .map(|folder| find_apart(folder))
                .collect::<Result<_, _>>()?,
            state: real_state,
        })
    }

    #[must_use]
    pub fn statements(&self) -> &BTreeSet<PathBuf> {
        &self.statements
    }

    #[must_use]
    pub fn outbox(&self) -> Option<&OutboxFolder> {
        self.outbox.as_ref()
    }

    #[must_use]
    pub fn state(&self) -> &Path {
        &self.state
    }

    #[must_use]
    pub fn may_use(&self, real_path: &Path) -> bool {
        !overlap(&self.state, real_path)
    }
}

fn find(folder: &Path) -> Result<PathBuf, WorkspaceProblem> {
    find_folder(folder).map_err(|_| unavailable(folder))
}

fn unavailable(folder: &Path) -> WorkspaceProblem {
    WorkspaceProblem::FolderUnavailable(folder.to_path_buf())
}

fn overlap(one: &Path, other: &Path) -> bool {
    one.starts_with(other) || other.starts_with(one)
}
