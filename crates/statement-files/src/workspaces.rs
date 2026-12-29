use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::workspace_folders::WorkspaceFolders;

#[derive(Debug)]
pub struct Workspaces {
    folders: BTreeMap<String, WorkspaceFolders>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceProblem {
    FolderUnavailable(PathBuf),
    FoldersOverlap(PathBuf, PathBuf),
}

impl Workspaces {
    pub fn open(declared: &BTreeMap<String, Vec<PathBuf>>) -> Result<Self, WorkspaceProblem> {
        let mut real_paths: Vec<(PathBuf, &Path)> = Vec::new();
        let mut folders = BTreeMap::new();
        for (name, declared_folders) in declared {
            let mut workspace = WorkspaceFolders::default();
            for folder in declared_folders {
                let unavailable = |_| WorkspaceProblem::FolderUnavailable(folder.clone());
                let real_path = fs::canonicalize(folder).map_err(unavailable)?;
                if let Some((_, other)) = real_paths.iter().find(|(other, _)| {
                    other.starts_with(&real_path) || real_path.starts_with(other)
                }) {
                    return Err(WorkspaceProblem::FoldersOverlap(
                        other.to_path_buf(),
                        folder.clone(),
                    ));
                }
                workspace
                    .authorize(folder, &real_path)
                    .map_err(unavailable)?;
                real_paths.push((real_path, folder));
            }
            folders.insert(name.clone(), workspace);
        }
        Ok(Self { folders })
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&WorkspaceFolders> {
        self.folders.get(name)
    }
}
