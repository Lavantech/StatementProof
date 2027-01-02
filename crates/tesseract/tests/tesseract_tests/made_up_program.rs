use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use tempfile::TempDir;

pub(crate) struct MadeUpProgram {
    folder: TempDir,
}

impl MadeUpProgram {
    pub(crate) fn that_runs(script: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let program = Self { folder };
        fs::write(program.path(), format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(program.path(), Permissions::from_mode(0o700)).unwrap();
        program
    }

    pub(crate) fn that_answers(text: &str) -> Self {
        let program =
            Self::that_runs("cat > \"$0.seen\"\necho \"$@\" > \"$0.asked\"\ncat \"$0.answer\"");
        fs::write(program.beside("answer"), text).unwrap();
        program
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.folder.path().join("tesseract")
    }

    pub(crate) fn beside(&self, name: &str) -> PathBuf {
        self.path().with_extension(name)
    }
}
