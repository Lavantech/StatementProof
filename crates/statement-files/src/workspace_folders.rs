use std::io::{self, Read};
use std::path::{Path, PathBuf};

use cap_std::ambient_authority;
use cap_std::fs::{Dir, DirEntry};
use sha2::{Digest, Sha256};
use syncengine_application::{
    Document, FileListing, FileProblem, RefusedFile, StatementFile, StatementSource, TooManyFiles,
};
use syncengine_domain::Fingerprint;

const STATEMENT_EXTENSIONS: [&str; 3] = ["csv", "pdf", "xlsx"];
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

#[derive(Debug, Default)]
pub struct WorkspaceFolders {
    folders: Vec<AuthorizedFolder>,
}

#[derive(Debug)]
struct AuthorizedFolder {
    declared: PathBuf,
    directory: Dir,
}

enum Entry {
    Folder,
    Statement,
    Other,
}

impl WorkspaceFolders {
    pub(crate) fn authorize(&mut self, declared: &Path, real_path: &Path) -> io::Result<()> {
        self.folders.push(AuthorizedFolder {
            declared: declared.to_path_buf(),
            directory: Dir::open_ambient_dir(real_path, ambient_authority())?,
        });
        Ok(())
    }
}

impl StatementSource for WorkspaceFolders {
    fn list(&self) -> Result<FileListing, TooManyFiles> {
        let mut listing = FileListing::default();
        let mut entries_left = MAX_ENTRIES;
        for folder in &self.folders {
            folder.add_to(&mut listing, &mut entries_left)?;
        }
        Ok(listing)
    }

    fn read(&self, file: &StatementFile) -> Result<Document, FileProblem> {
        let folder = self
            .folders
            .iter()
            .find(|folder| folder.declared == file.folder())
            .ok_or(FileProblem::UndeclaredFolder)?;
        let bytes = folder.read(file.path())?;
        Ok(Document {
            fingerprint: Fingerprint::from_sha256(Sha256::digest(&bytes).into()),
            bytes,
        })
    }
}

impl AuthorizedFolder {
    fn add_to(
        &self,
        listing: &mut FileListing,
        entries_left: &mut usize,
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
                match entry.and_then(|entry| self.classify(&entry, &path)) {
                    Ok(Entry::Folder) => unvisited.push(path),
                    Ok(Entry::Statement) => listing.files.push(self.file(path)),
                    Ok(Entry::Other) => {
                        listing.other_files = listing.other_files.saturating_add(1);
                    }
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

    fn classify(&self, entry: &DirEntry, path: &Path) -> io::Result<Entry> {
        if entry.file_name().as_encoded_bytes().starts_with(b".") {
            return Ok(Entry::Other);
        }
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            return Ok(Entry::Folder);
        }
        let is_file = file_type.is_file()
            || (file_type.is_symlink() && self.directory.metadata(path)?.is_file());
        Ok(if is_file && has_statement_extension(path) {
            Entry::Statement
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
        StatementFile::new(self.declared.clone(), path)
    }

    fn refuse(&self, path: PathBuf, error: &io::Error) -> RefusedFile {
        RefusedFile {
            file: self.file(path),
            problem: problem_of(error),
        }
    }
}

fn has_statement_extension(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        STATEMENT_EXTENSIONS
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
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
