use std::path::{Path, PathBuf};

use statementproof_domain::{Fingerprint, private_debug};

pub trait StatementSource: Sync {
    fn list(&self) -> Result<FileListing, TooManyFiles>;

    fn read(&self, file: &StatementFile) -> Result<Document, FileProblem>;
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StatementFile {
    folder: PathBuf,
    path: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileListing {
    pub files: Vec<StatementFile>,
    pub refused: Vec<RefusedFile>,
    pub other_files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedFile {
    pub file: StatementFile,
    pub problem: FileProblem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileProblem {
    OutsideFolder,
    NotAFile,
    TooLarge,
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyFiles;

#[derive(Clone)]
pub struct Document {
    pub fingerprint: Fingerprint,
    pub bytes: Vec<u8>,
}

impl StatementFile {
    #[must_use]
    pub fn new(folder: PathBuf, path: PathBuf) -> Self {
        Self { folder, path }
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

private_debug!(StatementFile {});
private_debug!(Document {});
