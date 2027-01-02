use std::fs::{self, File, OpenOptions, Permissions};
use std::io;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::config::DbConfig;
use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};
use rusqlite_migration::{M, MigrationDefinitionError, Migrations};
use statementproof_application::StoreProblem;

use crate::Retention;
use crate::retention::forget_old_details;

const OWNER_ONLY: u32 = 0o600;
const FILE_NAME: &str = "statementproof.sqlite";
const MIGRATIONS: [&str; 7] = [
    include_str!("migrations/0001_initial.sql"),
    include_str!("migrations/0002_foreign_details.sql"),
    include_str!("migrations/0003_transaction_kinds.sql"),
    include_str!("migrations/0004_export_folder.sql"),
    include_str!("migrations/0005_folder_of_each_export.sql"),
    include_str!("migrations/0006_exports_of_a_statement.sql"),
    include_str!("migrations/0007_confirmed_scans.sql"),
];
const LONGEST_WAIT_FOR_ANOTHER_PROCESS: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct WorkspaceStore {
    connection: Arc<Mutex<Connection>>,
    retention: Retention,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenProblem {
    Unavailable,
    FromANewerVersion,
    Damaged,
}

impl WorkspaceStore {
    pub fn open(state_folder: &Path, retention: Retention) -> Result<Self, OpenProblem> {
        if retention == Retention::Stateless {
            return Self::in_memory();
        }
        let mut connection = open_file(state_folder)?;
        prepare(&mut connection)?;
        forget_old_details(&mut connection, retention).map_err(|_| OpenProblem::Unavailable)?;
        Ok(Self::new(connection, retention))
    }

    pub fn in_memory() -> Result<Self, OpenProblem> {
        let mut connection = Connection::open_in_memory().map_err(|_| OpenProblem::Unavailable)?;
        prepare(&mut connection)?;
        Ok(Self::new(connection, Retention::Stateless))
    }

    fn new(connection: Connection, retention: Retention) -> Self {
        Self {
            connection: Arc::new(Mutex::new(connection)),
            retention,
        }
    }

    pub fn forget_old_details(&self) -> Result<(), StoreProblem> {
        forget_old_details(&mut self.connection(), self.retention).map_err(store_problem)
    }

    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn open_file(state_folder: &Path) -> Result<Connection, OpenProblem> {
    let folder = fs::canonicalize(state_folder).map_err(|_| OpenProblem::Unavailable)?;
    let path = folder.join(FILE_NAME);
    if create_private_file(&path).is_err() {
        make_private(&path).map_err(|_| OpenProblem::Unavailable)?;
    }
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE.union(OpenFlags::SQLITE_OPEN_NOFOLLOW),
    )
    .map_err(|_| OpenProblem::Unavailable)
}

fn create_private_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(OWNER_ONLY)
        .open(path)
}

fn make_private(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_file() {
        fs::set_permissions(path, Permissions::from_mode(OWNER_ONLY))?;
    }
    Ok(())
}

fn prepare(connection: &mut Connection) -> Result<(), OpenProblem> {
    let unavailable = |_: rusqlite::Error| OpenProblem::Unavailable;
    connection
        .busy_timeout(LONGEST_WAIT_FOR_ANOTHER_PROCESS)
        .map_err(unavailable)?;
    connection.set_transaction_behavior(TransactionBehavior::Immediate);
    connection
        .pragma_update(None, "secure_delete", true)
        .map_err(unavailable)?;
    connection
        .set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, true)
        .map_err(unavailable)?;
    let migrations = Migrations::new(MIGRATIONS.map(M::up).to_vec());
    migrations
        .to_latest(connection)
        .or_else(|_another_program_was_faster| migrations.to_latest(connection))
        .map_err(|error| match error {
            rusqlite_migration::Error::MigrationDefinition(
                MigrationDefinitionError::DatabaseTooFarAhead,
            ) => OpenProblem::FromANewerVersion,
            _ => OpenProblem::Damaged,
        })?;
    connection
        .pragma_update(None, "foreign_keys", true)
        .map_err(unavailable)
}

pub(crate) fn store_problem(error: rusqlite::Error) -> StoreProblem {
    match error {
        rusqlite::Error::FromSqlConversionFailure(..)
        | rusqlite::Error::InvalidColumnType(..)
        | rusqlite::Error::IntegralValueOutOfRange(..) => StoreProblem::Damaged,
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.code == ErrorCode::ConstraintViolation =>
        {
            StoreProblem::ChangedMeanwhile
        }
        _ => StoreProblem::Unavailable,
    }
}
