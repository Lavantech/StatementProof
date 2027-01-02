use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{OptionalExtension, Row, params};
use statementproof_application::{
    ExportFormat, ItemResult, PublishedFile, RecordedBalances, RecordedStatement, StatementHistory,
    StatementKey, StatementRevision, StoreProblem, VerifiedStatement,
};
use statementproof_domain::{Currency, Fingerprint, MaskedAccount, StatementPeriod};

use crate::WorkspaceStore;
use crate::export_records::{insert_export, read_exports};
use crate::statement_changes::{find_statement, insert_correction, insert_statement, key_values};
use crate::statement_rows::{read_statement, statement_key, statement_row};
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

const ALL_STATEMENTS: &str = "
    SELECT *, (
        SELECT coalesce(max(position) + 1, 0)
        FROM transaction_revisions
        WHERE statement = current_statements.id
    ) AS transactions
    FROM current_statements
    ORDER BY account_digits, currency, first_day, last_day";
const STATEMENTS_SHARING_DAYS: &str = "
    SELECT * FROM current_statements
    WHERE account_digits = ?1 AND first_day <= ?3 AND last_day >= ?2
    ORDER BY account_digits, currency, first_day, last_day";
const CURRENT_STATEMENT: &str = "
    SELECT * FROM current_statements
    WHERE account_digits = ?1 AND currency = ?2 AND first_day = ?3 AND last_day = ?4";
const RECORDED_CURRENCIES: &str = "
    SELECT DISTINCT currency FROM statements WHERE account_digits = ?1";
const RECORDED_PDFS: &str = "
    SELECT DISTINCT pdf_sha256, account_digits, currency, first_day, last_day
    FROM ai_page_readings
    JOIN statements ON statements.id = ai_page_readings.statement
    WHERE details_forgotten = 0";
const BANK_IDS_OUTSIDE: &str = "
    SELECT bank_id
    FROM current_transactions
    JOIN statements ON statements.id = current_transactions.statement
    WHERE bank_id IS NOT NULL AND account_digits = ?1 AND currency = ?2
        AND NOT (first_day = ?3 AND last_day = ?4)";

impl StatementHistory for WorkspaceStore {
    fn statements(&self) -> Result<Vec<RecordedStatement>, StoreProblem> {
        let connection = self.connection();
        let with_its_exports = |row: &Row<'_>| {
            let statement = statement_row(row)?;
            let transactions = row.get("transactions")?;
            Ok(RecordedStatement {
                exports: read_exports(&connection, statement.id)?,
                revision: statement.revision,
                opening_balance: statement.opening_balance,
                closing_balance: statement.closing_balance,
                transactions: (!statement.is_forgotten).then_some(transactions),
            })
        };
        connection
            .prepare_cached(ALL_STATEMENTS)
            .and_then(|mut query| query.query_map([], with_its_exports)?.collect())
            .map_err(store_problem)
    }

    fn details(
        &self,
        statement: &StatementRevision,
    ) -> Result<Option<VerifiedStatement>, StoreProblem> {
        let connection = self.connection();
        let key = key_values(&statement.key);
        let current = connection
            .prepare_cached(CURRENT_STATEMENT)
            .and_then(|mut query| query.query_row(key, statement_row).optional())
            .map_err(store_problem)?
            .filter(|current| current.revision == *statement)
            .ok_or(StoreProblem::ChangedMeanwhile)?;
        if current.is_forgotten {
            return Ok(None);
        }
        read_statement(&connection, &current).map(Some)
    }

    fn balances_sharing_days(
        &self,
        account: &MaskedAccount,
        period: StatementPeriod,
    ) -> Result<Vec<RecordedBalances>, StoreProblem> {
        let (first, last) = (period.first().to_string(), period.last().to_string());
        let balances = |row: &Row<'_>| {
            let statement = statement_row(row)?;
            Ok(RecordedBalances {
                revision: statement.revision,
                opening_balance: statement.opening_balance,
                closing_balance: statement.closing_balance,
                is_forgotten: statement.is_forgotten,
            })
        };
        self.connection()
            .prepare_cached(STATEMENTS_SHARING_DAYS)
            .and_then(|mut query| {
                let values = params![account.last_digits(), first, last];
                query.query_map(values, balances)?.collect()
            })
            .map_err(store_problem)
    }

    fn recorded_pdfs(&self) -> Result<BTreeMap<Fingerprint, StatementKey>, StoreProblem> {
        self.connection()
            .prepare_cached(RECORDED_PDFS)
            .and_then(|mut query| {
                query
                    .query_map([], |row| {
                        let pdf = Fingerprint::from_sha256(row.get("pdf_sha256")?);
                        Ok((pdf, statement_key(row)?))
                    })?
                    .collect()
            })
            .map_err(store_problem)
    }

    fn recorded_currencies(
        &self,
        account: &MaskedAccount,
    ) -> Result<BTreeSet<Currency>, StoreProblem> {
        let connection = self.connection();
        let mut query = connection
            .prepare_cached(RECORDED_CURRENCIES)
            .map_err(store_problem)?;
        let currency = |row: &Row<'_>| row.get("currency").map(|Stored(currency)| currency);
        query
            .query_map([account.last_digits()], currency)
            .and_then(Iterator::collect)
            .map_err(store_problem)
    }

    fn bank_ids_outside(&self, statement: &StatementKey) -> Result<BTreeSet<String>, StoreProblem> {
        let connection = self.connection();
        let mut query = connection
            .prepare_cached(BANK_IDS_OUTSIDE)
            .map_err(store_problem)?;
        query
            .query_map(key_values(statement), |row| row.get("bank_id"))
            .and_then(Iterator::collect)
            .map_err(store_problem)
    }

    fn record_result(
        &mut self,
        pdf: &Fingerprint,
        result: &ItemResult,
    ) -> Result<(), StoreProblem> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(store_problem)?;
        let statement = match result {
            ItemResult::New(statement) => insert_statement(&transaction, statement)?,
            ItemResult::Corrected(correction) => insert_correction(&transaction, correction)?,
            ItemResult::Unchanged(key) => find_statement(&transaction, key)?,
            ItemResult::NeedsReview(_) => return Ok(()),
        };
        transaction
            .prepare_cached("UPDATE ai_page_readings SET statement = ?1 WHERE pdf_sha256 = ?2")
            .and_then(|mut update| update.execute(params![statement, pdf.sha256().as_slice()]))
            .map_err(store_problem)?;
        transaction.commit().map_err(store_problem)
    }

    fn record_export(
        &mut self,
        exported: &StatementRevision,
        format: ExportFormat,
        positions: &BTreeSet<usize>,
        file: &PublishedFile,
    ) -> Result<(), StoreProblem> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(store_problem)?;
        insert_export(&transaction, exported, format, positions, file)?;
        transaction.commit().map_err(store_problem)
    }
}
