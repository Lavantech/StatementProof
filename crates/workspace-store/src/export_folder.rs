use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use rusqlite::OptionalExtension;
use statementproof_application::StoreProblem;

use crate::WorkspaceStore;
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

impl WorkspaceStore {
    pub fn export_folder(&self) -> Result<Option<PathBuf>, StoreProblem> {
        self.connection()
            .query_row("SELECT real_path FROM export_folder", [], |row| {
                row.get("real_path").map(|Stored(real_path)| real_path)
            })
            .optional()
            .map_err(store_problem)
    }

    pub fn choose_export_folder(&self, real_path: &Path) -> Result<(), StoreProblem> {
        self.connection()
            .execute(
                "INSERT OR REPLACE INTO export_folder (only_row, real_path) VALUES (1, ?1)",
                [real_path.as_os_str().as_bytes()],
            )
            .map(drop)
            .map_err(store_problem)
    }
}
