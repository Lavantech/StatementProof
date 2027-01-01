use std::env::home_dir;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const HOME: &str = "~";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnusableFolder {
    NotAFullPath,
    NotFound,
    Unreadable,
    Unwritable,
}

pub fn find_folder(named: &Path) -> Result<PathBuf, UnusableFolder> {
    let path = from_home(named).ok_or(UnusableFolder::NotAFullPath)?;
    let real_path = fs::canonicalize(path).map_err(|error| problem_of(&error))?;
    fs::read_dir(&real_path)
        .map(|_| real_path)
        .map_err(|error| problem_of(&error))
}

#[must_use]
pub fn shorten_home(real_path: &Path) -> PathBuf {
    let home = home_dir().and_then(|home| fs::canonicalize(home).ok());
    let home = home.filter(|home| home.parent().is_some());
    home.and_then(|home| real_path.strip_prefix(home).ok())
        .map_or_else(
            || real_path.to_path_buf(),
            |inside| Path::new(HOME).join(inside),
        )
}

pub(crate) fn from_home(named: &Path) -> Option<PathBuf> {
    let path = match named.strip_prefix(HOME) {
        Ok(inside) => home_dir()?.join(inside),
        Err(_) => named.to_path_buf(),
    };
    path.is_absolute().then_some(path)
}

pub(crate) fn problem_of(error: &io::Error) -> UnusableFolder {
    match error.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => UnusableFolder::NotFound,
        _ => UnusableFolder::Unreadable,
    }
}
