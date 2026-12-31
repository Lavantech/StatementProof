use std::collections::BTreeSet;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use statementproof_application::StoreProblem;

use crate::WorkspaceStore;
use crate::workspace_store::store_problem;

impl WorkspaceStore {
    pub fn permitted_folders(&self) -> Result<BTreeSet<PathBuf>, StoreProblem> {
        read_folders(&self.connection()).map_err(store_problem)
    }

    pub fn permit_folder(&self, real_path: &Path) -> Result<(), StoreProblem> {
        self.connection()
            .execute(
                "INSERT OR IGNORE INTO permitted_folders (real_path) VALUES (?1)",
                [real_path.as_os_str().as_bytes()],
            )
            .map(drop)
            .map_err(store_problem)
    }

    pub fn forget_folder(&self, real_path: &Path) -> Result<bool, StoreProblem> {
        self.connection()
            .execute(
                "DELETE FROM permitted_folders WHERE real_path = ?1",
                [real_path.as_os_str().as_bytes()],
            )
            .map(|forgotten| forgotten > 0)
            .map_err(store_problem)
    }
}

fn read_folders(connection: &Connection) -> rusqlite::Result<BTreeSet<PathBuf>> {
    connection
        .prepare_cached("SELECT real_path FROM permitted_folders")?
        .query_map([], |row| {
            let real_path = OsString::from_vec(row.get("real_path")?);
            Ok(PathBuf::from(real_path))
        })?
        .collect()
}
