use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use cap_std::ambient_authority;
use cap_std::fs::{Dir, DirEntry};
use statementproof_application::{
    Document, FileListing, FileProblem, RefusedFile, StatementFile, StatementSource, TooManyFiles,
};

use crate::file_fingerprint::fingerprint;

const STATEMENT_EXTENSION: &str = "pdf";
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

#[derive(Debug)]
pub struct StatementFolders {
    opened: Vec<OpenedFolder>,
    refused: Vec<RefusedFile>,
    exported: BTreeSet<String>,
}

#[derive(Debug)]
struct OpenedFolder {
    real_path: PathBuf,
    directory: Dir,
}

enum Entry {
    Folder,
    Statement,
    Other,
    Ignored,
}

impl StatementFolders {
    #[must_use]
    pub fn open(real_paths: &BTreeSet<PathBuf>, exported: BTreeSet<String>) -> Self {
        let is_inside_another = |folder: &PathBuf| {
            let mut others = real_paths.iter().filter(|other| *other != folder);
            others.any(|other| folder.starts_with(other))
        };
        let mut folders = Self {
            opened: Vec::new(),
            refused: Vec::new(),
            exported,
        };
        for folder in real_paths {
            if is_inside_another(folder) {
                continue;
            }
            match OpenedFolder::open(folder) {
                Ok(opened) => folders.opened.push(opened),
                Err(problem) => folders.refused.push(RefusedFile {
                    file: StatementFile::new(folder.clone(), PathBuf::new()),
                    problem,
                }),
            }
        }
        folders
    }
}

impl StatementSource for StatementFolders {
    fn list(&self) -> Result<FileListing, TooManyFiles> {
        let mut listing = FileListing {
            refused: self.refused.clone(),
            ..FileListing::default()
        };
        let mut entries_left = MAX_ENTRIES;
        for folder in &self.opened {
            folder.add_to(&mut listing, &mut entries_left, &self.exported)?;
        }
        Ok(listing)
    }

    fn read(&self, file: &StatementFile) -> Result<Document, FileProblem> {
        let folder = self
            .opened
            .iter()
            .find(|folder| folder.real_path == file.folder())
            .ok_or(FileProblem::OutsideFolder)?;
        let bytes = folder.read(file.path())?;
        Ok(Document {
            fingerprint: fingerprint(&bytes),
            bytes,
        })
    }
}

impl OpenedFolder {
    fn open(folder: &Path) -> Result<Self, FileProblem> {
        let real_path = fs::canonicalize(folder).map_err(|error| problem_of(&error))?;
        if real_path != folder {
            return Err(FileProblem::OutsideFolder);
        }
        let directory = Dir::open_ambient_dir(folder, ambient_authority());
        Ok(Self {
            directory: directory.map_err(|error| problem_of(&error))?,
            real_path,
        })
    }

    fn add_to(
        &self,
        listing: &mut FileListing,
        entries_left: &mut usize,
        exported: &BTreeSet<String>,
    ) -> Result<(), TooManyFiles> {
        let mut unvisited = vec![PathBuf::new()];
        while let Some(subfolder) = unvisited.pop() {
            let entries = match self.entries_of(&subfolder) {
                Ok(entries) => entries,
                Err(error) => {
                    listing.refused.push(self.refuse(subfolder, &error));
                    continue;
                }
            };
            for entry in entries {
                *entries_left = entries_left.checked_sub(1).ok_or(TooManyFiles)?;
                let path = match &entry {
                    Ok(entry) => subfolder.join(entry.file_name()),
                    Err(_) => subfolder.clone(),
                };
                match entry.and_then(|entry| self.classify(&entry, &path, exported)) {
                    Ok(Entry::Folder) => unvisited.push(path),
                    Ok(Entry::Statement) => listing.files.push(self.file(path)),
                    Ok(Entry::Other) => {
                        listing.other_files = listing.other_files.saturating_add(1);
                    }
                    Ok(Entry::Ignored) => {}
                    Err(error) => listing.refused.push(self.refuse(path, &error)),
                }
            }
        }
        Ok(())
    }

    fn entries_of(&self, subfolder: &Path) -> io::Result<Vec<io::Result<DirEntry>>> {
        let entries = if subfolder.as_os_str().is_empty() {
            self.directory.entries()
        } else {
            self.directory.read_dir(subfolder)
        };
        Ok(entries?.take(MAX_ENTRIES.saturating_add(1)).collect())
    }

    fn classify(
        &self,
        entry: &DirEntry,
        path: &Path,
        exported: &BTreeSet<String>,
    ) -> io::Result<Entry> {
        let name = entry.file_name();
        if name.as_encoded_bytes().starts_with(b".") {
            return Ok(Entry::Ignored);
        }
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            return Ok(Entry::Folder);
        }
        let is_file = file_type.is_file()
            || (file_type.is_symlink() && self.directory.metadata(path)?.is_file());
        Ok(if is_file && has_statement_extension(path) {
            Entry::Statement
        } else if name.to_str().is_some_and(|name| exported.contains(name)) {
            Entry::Ignored
        } else {
            Entry::Other
        })
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, FileProblem> {
        let metadata = self.directory.metadata(path).map_err(|e| problem_of(&e))?;
        if !metadata.is_file() {
            return Err(FileProblem::NotAFile);
        }
        let mut bytes = Vec::new();
        let read = self
            .directory
            .open(path)
            .and_then(|file| {
                file.take(MAX_BYTES.saturating_add(1))
                    .read_to_end(&mut bytes)
            })
            .map_err(|e| problem_of(&e))?;
        if u64::try_from(read).is_ok_and(|read| read <= MAX_BYTES) {
            Ok(bytes)
        } else {
            Err(FileProblem::TooLarge)
        }
    }

    fn file(&self, path: PathBuf) -> StatementFile {
        StatementFile::new(self.real_path.clone(), path)
    }

    fn refuse(&self, path: PathBuf, error: &io::Error) -> RefusedFile {
        RefusedFile {
            file: self.file(path),
            problem: problem_of(error),
        }
    }
}

fn has_statement_extension(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(STATEMENT_EXTENSION))
}

fn problem_of(error: &io::Error) -> FileProblem {
    let is_refused_by_cap_std =
        error.kind() == io::ErrorKind::PermissionDenied && error.raw_os_error().is_none();
    if is_refused_by_cap_std {
        FileProblem::OutsideFolder
    } else {
        FileProblem::Unreadable
    }
}
