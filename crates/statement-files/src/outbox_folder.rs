use std::io::{self, Write};
use std::path::Path;

use cap_std::ambient_authority;
use cap_std::fs::{Dir, Permissions, PermissionsExt};
use cap_tempfile::TempFile;
use statementproof_application::{Outbox, OutboxProblem, PublishedFile};

use crate::file_fingerprint::fingerprint;

const OWNER_ONLY: u32 = 0o600;
const FINGERPRINT_BYTES_IN_THE_NAME: usize = 4;

#[derive(Debug)]
pub struct OutboxFolder {
    directory: Dir,
}

impl OutboxFolder {
    pub(crate) fn open(real_path: &Path) -> io::Result<Self> {
        Ok(Self {
            directory: Dir::open_ambient_dir(real_path, ambient_authority())?,
        })
    }

    fn write_atomically(&self, name: &str, content: &[u8]) -> io::Result<()> {
        let mut file = TempFile::new(&self.directory)?;
        file.as_file()
            .set_permissions(Permissions::from_mode(OWNER_ONLY))?;
        file.write_all(content)?;
        file.as_file().sync_all()?;
        file.replace(name)
    }
}

impl Outbox for OutboxFolder {
    fn publish(
        &self,
        name: &str,
        extension: &str,
        content: &[u8],
    ) -> Result<PublishedFile, OutboxProblem> {
        let fingerprint = fingerprint(content);
        let suffix: String = fingerprint
            .sha256()
            .iter()
            .take(FINGERPRINT_BYTES_IN_THE_NAME)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let name = format!("{name}-{suffix}.{extension}");
        match self.directory.read(&name) {
            Ok(existing) if existing == content => self
                .directory
                .set_permissions(&name, Permissions::from_mode(OWNER_ONLY))
                .map_err(|_| OutboxProblem::Unwritable)?,
            Ok(_) => return Err(OutboxProblem::NameTaken),
            Err(error) if error.kind() == io::ErrorKind::NotFound => self
                .write_atomically(&name, content)
                .map_err(|_| OutboxProblem::Unwritable)?,
            Err(_) => return Err(OutboxProblem::Unwritable),
        }
        Ok(PublishedFile { name, fingerprint })
    }

    fn keep_published_files(&self) -> Result<(), OutboxProblem> {
        let directory = self.directory.open(".");
        directory
            .and_then(|directory| directory.sync_all())
            .map_err(|_| OutboxProblem::Unwritable)
    }
}
