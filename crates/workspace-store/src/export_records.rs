use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::ffi::OsStrExt;

use rusqlite::{Connection, Row, Transaction, params};
use statementproof_application::{
    ExportFormat, FileState, PublishedFile, RecordedExport, StatementRevision, StoreProblem,
};

use crate::WorkspaceStore;
use crate::statement_changes::find_statement;
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

const CURRENT_EXPORTS: &str = "
    SELECT export, format, folder, file_name, position
    FROM current_exports
    WHERE statement = ?1";
const INSERT_EXPORT: &str = "
    INSERT INTO exports (statement, revision, format, folder, file_name, file_sha256)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
const INSERT_EXPORTED_TRANSACTIONS: &str = "
    INSERT INTO exported_transactions (export, statement, position, revision)
    SELECT ?1, statement, position, max(revision)
    FROM transaction_revisions
    WHERE statement = ?2 AND revision <= ?3 AND position IN (SELECT value FROM json_each(?4))
    GROUP BY position";

impl WorkspaceStore {
    pub fn exported_files(&self) -> Result<BTreeSet<String>, StoreProblem> {
        read_file_names(&self.connection()).map_err(store_problem)
    }
}

fn read_file_names(connection: &Connection) -> rusqlite::Result<BTreeSet<String>> {
    connection
        .prepare_cached("SELECT file_name FROM exports")?
        .query_map([], |row| row.get("file_name"))?
        .collect()
}

pub(crate) fn read_exports(
    connection: &Connection,
    statement: i64,
) -> rusqlite::Result<Vec<RecordedExport>> {
    let mut query = connection.prepare_cached(CURRENT_EXPORTS)?;
    let mut rows = query.query([statement])?;
    let mut exports: BTreeMap<i64, RecordedExport> = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let export = match exports.entry(row.get("export")?) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => new.insert(export_without_positions(row)?),
        };
        export.positions.insert(row.get("position")?);
    }
    Ok(exports.into_values().collect())
}

fn export_without_positions(row: &Row<'_>) -> rusqlite::Result<RecordedExport> {
    let Stored(format) = row.get("format")?;
    let folder: Option<Stored<_>> = row.get("folder")?;
    Ok(RecordedExport {
        format,
        folder: folder.map(|Stored(folder)| folder),
        file_name: row.get("file_name")?,
        positions: BTreeSet::new(),
        state: FileState::NotChecked,
    })
}

pub(crate) fn insert_export(
    transaction: &Transaction<'_>,
    exported: &StatementRevision,
    format: ExportFormat,
    positions: &BTreeSet<usize>,
    file: &PublishedFile,
) -> Result<(), StoreProblem> {
    let statement = find_statement(transaction, &exported.key)?;
    let export = transaction
        .prepare_cached(INSERT_EXPORT)
        .and_then(|mut insert| {
            insert.insert(params![
                statement,
                exported.revision,
                format.code(),
                file.folder.as_os_str().as_bytes(),
                file.name,
                file.fingerprint.sha256().as_slice(),
            ])
        })
        .map_err(store_problem)?;
    let positions: Vec<String> = positions.iter().map(usize::to_string).collect();
    let inserted = transaction
        .prepare_cached(INSERT_EXPORTED_TRANSACTIONS)
        .and_then(|mut insert| {
            let positions = format!("[{}]", positions.join(","));
            insert.execute(params![export, statement, exported.revision, positions])
        })
        .map_err(store_problem)?;
    if inserted == positions.len() {
        Ok(())
    } else {
        Err(StoreProblem::ChangedMeanwhile)
    }
}
