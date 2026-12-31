use std::collections::{BTreeMap, BTreeSet};

use rusqlite::types::FromSqlError;
use rusqlite::{Connection, Row, params};
use statementproof_application::{
    ExportFormat, ItemResult, PostedTransaction, PublishedFile, RecordedBalances,
    RecordedStatement, StatementContents, StatementHistory, StatementKey, StatementRevision,
    StoreProblem, VerifiedStatement,
};
use statementproof_domain::{
    AmountOwed, Date, Fingerprint, ForeignDetails, MaskedAccount, Money, StatementPeriod,
    TransactionKind,
};

use crate::WorkspaceStore;
use crate::export_records::insert_export;
use crate::statement_changes::{find_statement, insert_correction, insert_statement};
use crate::stored_values::Stored;
use crate::workspace_store::store_problem;

const STATEMENTS: &str = "
    SELECT id, account_digits, currency, first_day, last_day, details_forgotten,
        revision, opening_cents, closing_cents, balance_date
    FROM current_statements
    WHERE (?1 IS NULL OR account_digits = ?1)
        AND (?2 IS NULL OR last_day >= ?2)
        AND (?3 IS NULL OR first_day <= ?3)
    ORDER BY account_digits, currency, first_day, last_day";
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
const TRANSACTIONS: &str = "
    SELECT posted, transacted, cents, description, bank_id, foreign_amount, foreign_currency,
        exchange_rate, kind, category
    FROM current_transactions
    WHERE statement = ?1
    ORDER BY position";
const EXPORTED: &str = "SELECT format, position FROM current_exports WHERE statement = ?1";

struct StatementRow {
    id: i64,
    revision: StatementRevision,
    opening_balance: AmountOwed,
    closing_balance: AmountOwed,
    balance_date: Date,
    is_forgotten: bool,
}

impl StatementHistory for WorkspaceStore {
    fn statements(&self) -> Result<Vec<RecordedStatement>, StoreProblem> {
        read_statements(&self.connection(), None, None, None)
    }

    fn statements_sharing_days(
        &self,
        account: &MaskedAccount,
        period: StatementPeriod,
    ) -> Result<Vec<RecordedStatement>, StoreProblem> {
        read_statements(
            &self.connection(),
            Some(account.last_digits()),
            Some(period.first()),
            Some(period.last()),
        )
    }

    fn balances_sharing_days(
        &self,
        account: &MaskedAccount,
        period: StatementPeriod,
    ) -> Result<Vec<RecordedBalances>, StoreProblem> {
        let rows = read_rows(
            &self.connection(),
            Some(account.last_digits()),
            Some(period.first()),
            Some(period.last()),
        )?;
        let balances = rows.into_iter().map(|row| RecordedBalances {
            key: row.revision.key,
            opening_balance: row.opening_balance,
            closing_balance: row.closing_balance,
            is_forgotten: row.is_forgotten,
        });
        Ok(balances.collect())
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

    fn bank_ids_outside(&self, statement: &StatementKey) -> Result<BTreeSet<String>, StoreProblem> {
        let connection = self.connection();
        let mut query = connection
            .prepare_cached(BANK_IDS_OUTSIDE)
            .map_err(store_problem)?;
        query
            .query_map(
                params![
                    statement.account.last_digits(),
                    statement.currency.code(),
                    statement.period.first().to_string(),
                    statement.period.last().to_string(),
                ],
                |row| row.get("bank_id"),
            )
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
            .execute(
                "UPDATE ai_page_readings SET statement = ?1 WHERE pdf_sha256 = ?2",
                params![statement, pdf.sha256().as_slice()],
            )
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

fn read_statements(
    connection: &Connection,
    account_digits: Option<&str>,
    from: Option<Date>,
    until: Option<Date>,
) -> Result<Vec<RecordedStatement>, StoreProblem> {
    read_rows(connection, account_digits, from, until)?
        .into_iter()
        .map(|row| {
            let details = if row.is_forgotten {
                None
            } else {
                Some(read_statement(connection, &row)?)
            };
            Ok(RecordedStatement {
                revision: row.revision,
                opening_balance: row.opening_balance,
                closing_balance: row.closing_balance,
                details,
                exported: read_exported(connection, row.id)?,
            })
        })
        .collect()
}

fn read_rows(
    connection: &Connection,
    account_digits: Option<&str>,
    from: Option<Date>,
    until: Option<Date>,
) -> Result<Vec<StatementRow>, StoreProblem> {
    connection
        .prepare_cached(STATEMENTS)
        .and_then(|mut query| {
            query
                .query_map(
                    params![
                        account_digits,
                        from.map(|day| day.to_string()),
                        until.map(|day| day.to_string()),
                    ],
                    statement_row,
                )?
                .collect()
        })
        .map_err(store_problem)
}

fn statement_key(row: &Row<'_>) -> rusqlite::Result<StatementKey> {
    let Stored(first): Stored<Date> = row.get("first_day")?;
    let Stored(last): Stored<Date> = row.get("last_day")?;
    let Stored(account) = row.get("account_digits")?;
    let Stored(currency) = row.get("currency")?;
    let period = StatementPeriod::new(first, last).ok_or(FromSqlError::InvalidType)?;
    Ok(StatementKey {
        account,
        currency,
        period,
    })
}

fn statement_row(row: &Row<'_>) -> rusqlite::Result<StatementRow> {
    let Stored(balance_date) = row.get("balance_date")?;
    Ok(StatementRow {
        id: row.get("id")?,
        revision: StatementRevision {
            key: statement_key(row)?,
            revision: row.get("revision")?,
        },
        opening_balance: AmountOwed::from_cents(row.get("opening_cents")?),
        closing_balance: AmountOwed::from_cents(row.get("closing_cents")?),
        balance_date,
        is_forgotten: row.get("details_forgotten")?,
    })
}

fn read_statement(
    connection: &Connection,
    statement: &StatementRow,
) -> Result<VerifiedStatement, StoreProblem> {
    let currency = statement.revision.key.currency;
    let mut query = connection
        .prepare_cached(TRANSACTIONS)
        .map_err(store_problem)?;
    let transactions = query
        .query_map([statement.id], |row| {
            let (
                Stored(posted),
                transacted,
                cents,
                description,
                bank_id,
                foreign_amount,
                foreign_currency,
                exchange_rate,
                kind,
                category,
            ) = row.try_into()?;
            let transacted: Option<Stored<Date>> = transacted;
            let kind: Option<Stored<TransactionKind>> = kind;
            Ok(PostedTransaction {
                posted,
                transacted: transacted.map(|Stored(date)| date),
                kind: kind.map(|Stored(kind)| kind),
                amount: Money::from_cents(cents, currency),
                description,
                category,
                foreign: ForeignDetails {
                    amount: foreign_amount,
                    currency: foreign_currency,
                    exchange_rate,
                },
                bank_id,
            })
        })
        .and_then(Iterator::collect)
        .map_err(store_problem)?;
    let contents = StatementContents {
        key: statement.revision.key.clone(),
        opening_balance: statement.opening_balance,
        closing_balance: statement.closing_balance,
        balance_date: statement.balance_date,
        transactions,
    };
    VerifiedStatement::from_record(contents).map_err(|_| StoreProblem::Damaged)
}

fn read_exported(
    connection: &Connection,
    statement: i64,
) -> Result<BTreeMap<ExportFormat, BTreeSet<usize>>, StoreProblem> {
    let mut query = connection.prepare_cached(EXPORTED).map_err(store_problem)?;
    let rows = query
        .query_map([statement], |row| {
            let (Stored(format), position) = row.try_into()?;
            Ok((format, position))
        })
        .map_err(store_problem)?;
    let mut exported: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for row in rows {
        let (format, position) = row.map_err(store_problem)?;
        exported.entry(format).or_default().insert(position);
    }
    Ok(exported)
}
