use std::collections::BTreeSet;

use rusqlite::{Connection, Transaction, params};
use statementproof_application::{ExportFormat, PublishedFile, StatementRevision, StoreProblem};

use crate::WorkspaceStore;
use crate::statement_changes::find_statement;
use crate::workspace_store::store_problem;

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

pub(crate) fn insert_export(
    transaction: &Transaction<'_>,
    exported: &StatementRevision,
    format: ExportFormat,
    positions: &BTreeSet<usize>,
    file: &PublishedFile,
) -> Result<(), StoreProblem> {
    let statement = find_statement(transaction, &exported.key)?;
    transaction
        .execute(
            "INSERT INTO exports (statement, revision, format, file_name, file_sha256)
            VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                statement,
                exported.revision,
                format.code(),
                file.name,
                file.fingerprint.sha256().as_slice(),
            ],
        )
        .map_err(store_problem)?;
    let export = transaction.last_insert_rowid();
    let mut insert = transaction
        .prepare_cached(
            "INSERT INTO exported_transactions (export, statement, position, revision)
            SELECT ?1, statement, position, max(revision) FROM transaction_revisions
            WHERE statement = ?2 AND position = ?3 AND revision <= ?4
            GROUP BY statement, position",
        )
        .map_err(store_problem)?;
    for position in positions {
        let inserted = insert
            .execute(params![export, statement, position, exported.revision])
            .map_err(store_problem)?;
        if inserted != 1 {
            return Err(StoreProblem::ChangedMeanwhile);
        }
    }
    Ok(())
}
