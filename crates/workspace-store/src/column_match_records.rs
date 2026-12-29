use rusqlite::types::FromSqlError;
use rusqlite::{Connection, OptionalExtension, params};
use statementproof_application::{ColumnMatch, ColumnMatchStore, StatementField, StoreProblem};

use crate::WorkspaceStore;
use crate::workspace_store::store_problem;

const BETWEEN_NAMES: &str = "\u{1f}";

impl ColumnMatchStore for WorkspaceStore {
    fn proposed_match(&self, names: &[String]) -> Result<Option<ColumnMatch>, StoreProblem> {
        read_match(&self.connection, names).map_err(store_problem)
    }

    fn record_proposed_match(
        &mut self,
        names: &[String],
        proposed: &ColumnMatch,
    ) -> Result<(), StoreProblem> {
        let transaction = self.connection.transaction().map_err(store_problem)?;
        transaction
            .execute(
                "INSERT INTO ai_column_matches (names) VALUES (?1)",
                [names.join(BETWEEN_NAMES)],
            )
            .map_err(store_problem)?;
        let id = transaction.last_insert_rowid();
        for (position, field) in proposed.iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO ai_matched_columns (column_match, position, field)
                    VALUES (?1, ?2, ?3)",
                    params![id, position, field.map(StatementField::code)],
                )
                .map_err(store_problem)?;
        }
        transaction.commit().map_err(store_problem)
    }
}

pub(crate) fn read_field(code: &str) -> rusqlite::Result<StatementField> {
    StatementField::from_code(code).ok_or(FromSqlError::InvalidType.into())
}

fn read_match(connection: &Connection, names: &[String]) -> rusqlite::Result<Option<ColumnMatch>> {
    let id: Option<i64> = connection
        .prepare_cached("SELECT id FROM ai_column_matches WHERE names = ?1")?
        .query_row([names.join(BETWEEN_NAMES)], |row| row.get(0))
        .optional()?;
    let Some(id) = id else {
        return Ok(None);
    };
    connection
        .prepare_cached(
            "SELECT field FROM ai_matched_columns WHERE column_match = ?1 ORDER BY position",
        )?
        .query_map([id], |row| {
            let field: Option<String> = row.get(0)?;
            field.as_deref().map(read_field).transpose()
        })?
        .collect::<rusqlite::Result<_>>()
        .map(Some)
}
