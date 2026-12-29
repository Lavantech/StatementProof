use std::collections::BTreeMap;

use rusqlite::types::FromSqlError;
use rusqlite::{OptionalExtension, Transaction, params};
use statementproof_application::{CategoryStore, StatementRevision, StoreProblem};
use statementproof_domain::Category;

use crate::WorkspaceStore;
use crate::statement_records::find_statement;
use crate::workspace_store::store_problem;

impl CategoryStore for WorkspaceStore {
    fn categories(
        &self,
        statement: &StatementRevision,
    ) -> Result<BTreeMap<usize, Category>, StoreProblem> {
        let id = find_statement(&self.connection, &statement.key)?;
        let mut query = self
            .connection
            .prepare_cached(
                "SELECT position, category
                FROM current_transactions JOIN transaction_categories
                    USING (statement, position, revision)
                WHERE statement = ?1",
            )
            .map_err(store_problem)?;
        query
            .query_map([id], |row| {
                let name: String = row.get("category")?;
                let category = Category::new(&name).ok_or(FromSqlError::InvalidType)?;
                Ok((row.get("position")?, category))
            })
            .and_then(Iterator::collect)
            .map_err(store_problem)
    }

    fn set_categories(
        &mut self,
        statement: &StatementRevision,
        categories: &BTreeMap<usize, Option<Category>>,
    ) -> Result<(), StoreProblem> {
        let transaction = self.connection.transaction().map_err(store_problem)?;
        let id = find_statement(&transaction, &statement.key)?;
        let current: u32 = transaction
            .query_row(
                "SELECT revision FROM current_statements WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .map_err(store_problem)?;
        if current != statement.revision {
            return Err(StoreProblem::ChangedMeanwhile);
        }
        for (position, category) in categories {
            set_category(&transaction, id, *position, category.as_ref())?;
        }
        transaction.commit().map_err(store_problem)
    }
}

fn set_category(
    transaction: &Transaction<'_>,
    statement: i64,
    position: usize,
    category: Option<&Category>,
) -> Result<(), StoreProblem> {
    let revision: Option<u32> = transaction
        .query_row(
            "SELECT revision FROM current_transactions WHERE statement = ?1 AND position = ?2",
            params![statement, position],
            |row| row.get(0),
        )
        .optional()
        .map_err(store_problem)?;
    let revision = revision.ok_or(StoreProblem::ChangedMeanwhile)?;
    transaction
        .execute(
            "DELETE FROM transaction_categories
            WHERE statement = ?1 AND position = ?2 AND revision = ?3",
            params![statement, position, revision],
        )
        .map_err(store_problem)?;
    if let Some(category) = category {
        transaction
            .execute(
                "INSERT INTO transaction_categories (statement, position, revision, category)
                VALUES (?1, ?2, ?3, ?4)",
                params![statement, position, revision, category.to_string()],
            )
            .map_err(store_problem)?;
    }
    Ok(())
}
