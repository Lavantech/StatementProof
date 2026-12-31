use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::UnusableFolder;
use crate::named_folder::from_home;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFolder {
    pub real_path: PathBuf,
    pub exists: bool,
}

pub fn plan_folder(named: &Path) -> Result<PlannedFolder, UnusableFolder> {
    let path = from_home(named).ok_or(UnusableFolder::NotAFullPath)?;
    let (missing, mut real_path) = path
        .ancestors()
        .find_map(|existing| {
            let real_path = fs::canonicalize(existing).ok()?;
            Some((path.strip_prefix(existing).ok()?, real_path))
        })
        .ok_or(UnusableFolder::Unwritable)?;
    let is_missing_a_plain_path = missing
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if !real_path.is_dir() || !is_missing_a_plain_path {
        return Err(UnusableFolder::Unwritable);
    }
    real_path.extend(missing);
    Ok(PlannedFolder {
        exists: missing.as_os_str().is_empty(),
        real_path,
    })
}
